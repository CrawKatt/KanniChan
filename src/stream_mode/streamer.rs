use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::app::paths::path_setting;
use crate::language::furigana;
use crate::setup_mode::components::whisper_gpu_runtime_loadable;
use crate::stream_mode::whisper_settings::{SpeechEngine, SpeechLanguage, WhisperSettings};
use crate::translate_mode::translate::{self, Direction, Translation};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use gpui_kit::base::async_util::Sender as EventSender;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
    WhisperVadContext, WhisperVadContextParams, WhisperVadParams,
};

const DEFAULT_WHISPER_MODEL: &str = "whisper/ggml-large-v3-turbo-q5_0.bin";
const DEFAULT_VAD_MODEL: &str = "whisper/ggml-silero-v6.2.0.bin";
const DEFAULT_TINYASR_DIR: &str = "tinyasr";
const SPANISH_MODEL: &str = "en-es-it-pt.tzf";
const JAPANESE_MODEL: &str = "ja.tzf";
const LID_MODEL: &str = "tinylid.bin";
const VAD_MODEL: &str = "silero_vad.onnx";
const SAMPLE_RATE: u32 = 16_000;
const FRAME_MS: usize = 30;
const STREAM_FRAME_MS: usize = 40;
const STREAM_FRAME_SAMPLES: usize = SAMPLE_RATE as usize * STREAM_FRAME_MS / 1000;
const WHISPER_PREVIEW_MS: usize = 480;
const AUTO_PREROLL_SAMPLES: usize = SAMPLE_RATE as usize * 400 / 1000;
const AUTO_DETECT_SPEECH_MS: f64 = 600.;
const MAX_AUTO_ONSET_SAMPLES: usize = SAMPLE_RATE as usize * 3;
const KNOWN_HALLUCINATIONS: &[&str] = &[
    "ご視聴ありがとうございました",
    "ご視聴ありがとうございます",
    "チャンネル登録",
    "Subtítulos realizados por la comunidad de Amara.org",
    "¡Suscríbete",
    "Gracias por ver",
];

#[derive(Clone)]
pub struct Subtitle {
    pub original: Translation,
    pub translation: Result<Translation, String>,
}

#[derive(Clone, Default)]
pub struct Captions {
    pub subtitle: Option<Subtitle>,
    pub partial: Option<Translation>,
}

pub enum StreamerEvent {
    Listening,
    Processing,
    Partial(u64, Translation),
    ClearPartial,
    Subtitle(u64, Subtitle),
    Failed(String),
}

struct Transcript {
    events: EventSender<StreamerEvent>,
    translator: Option<Sender<(u64, Translation)>>,
    sentence: u64,
    last_partial: String,
}

impl Transcript {
    fn new(events: EventSender<StreamerEvent>, live: bool, stop: Arc<AtomicBool>) -> Self {
        // Keep Ollama off the audio thread and translate completed sentences in order.
        let translator = live.then(|| {
            let (sender, queue) = mpsc::channel::<(u64, Translation)>();
            let output = events.clone();
            thread::spawn(move || {
                for (id, original) in queue {
                    if stop.load(Ordering::Relaxed) || output.is_closed() {
                        break;
                    }
                    let subtitle = translate_sentence(original);
                    if output
                        .try_send(StreamerEvent::Subtitle(id, subtitle))
                        .is_err()
                    {
                        break;
                    }
                }
            });
            sender
        });
        Self {
            events,
            translator,
            sentence: 0,
            last_partial: String::new(),
        }
    }

    fn partial(&mut self, japanese: bool, text: &str) {
        let text = text.trim();
        if text.is_empty() || text == self.last_partial || is_known_hallucination(text) {
            return;
        }
        self.last_partial.clear();
        self.last_partial.push_str(text);
        let original = build_original(japanese, text);
        let _ = self
            .events
            .try_send(StreamerEvent::Partial(self.sentence, original));
    }

    fn discard(&mut self) {
        if !self.last_partial.is_empty() {
            self.last_partial.clear();
            let _ = self.events.try_send(StreamerEvent::ClearPartial);
        }
    }

    fn commit(&mut self, japanese: bool, text: &str) {
        let text = text.trim();
        if text.is_empty() || is_known_hallucination(text) {
            self.discard();
            return;
        }

        let original = build_original(japanese, text);
        if let Some(translator) = &self.translator {
            if text != self.last_partial {
                let _ = self
                    .events
                    .try_send(StreamerEvent::Partial(self.sentence, original.clone()));
            }
            let _ = translator.send((self.sentence, original));
        } else {
            let subtitle = translate_sentence(original);
            let _ = self
                .events
                .try_send(StreamerEvent::Subtitle(self.sentence, subtitle));
        }
        self.last_partial.clear();
        self.sentence += 1;
    }
}

pub struct Streamer {
    stop: Arc<AtomicBool>,
}

impl Drop for Streamer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn start(
    events: EventSender<StreamerEvent>,
    engine: SpeechEngine,
    settings: WhisperSettings,
) -> Streamer {
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();

    thread::spawn(move || {
        let mut transcript =
            Transcript::new(events, settings.live_transcription, thread_stop.clone());
        let result = match engine {
            SpeechEngine::Whisper => listen_whisper(&mut transcript, &thread_stop, settings),
            SpeechEngine::TinyAsr => listen_tinyasr(&mut transcript, &thread_stop, settings),
        };

        if let Err(error) = result {
            let _ = transcript.events.try_send(StreamerEvent::Failed(error));
        }
    });

    Streamer { stop }
}

pub fn whisper_model_path() -> PathBuf {
    path_setting("WHISPER_MODEL", DEFAULT_WHISPER_MODEL)
}

pub fn vad_model_path() -> PathBuf {
    path_setting("VAD_MODEL", DEFAULT_VAD_MODEL)
}

pub fn tinyasr_model_path(file: &str) -> PathBuf {
    path_setting("TINYASR_MODELS", DEFAULT_TINYASR_DIR).join(file)
}

fn listen_whisper(
    transcript: &mut Transcript,
    stop: &AtomicBool,
    settings: WhisperSettings,
) -> Result<(), String> {
    let model = whisper_model_path();

    if !whisper_gpu_runtime_loadable() {
        return Err(t!("error.whisper_gpu_runtime_missing").to_string());
    }

    let mut context_params = WhisperContextParameters::default();
    context_params.flash_attn(true);

    let context = WhisperContext::new_with_params(&model, context_params).map_err(|error| {
        t!("error.whisper_load", path = model.display(), error = error).to_string()
    })?;

    let mut whisper = context
        .create_state()
        .map_err(|error| t!("error.whisper_prepare", error = error).to_string())?;

    let vad_model = vad_model_path();
    let mut vad_params = WhisperVadContextParams::new();
    vad_params.set_n_threads(settings.threads as i32);
    vad_params.set_use_gpu(false);

    let mut vad =
        WhisperVadContext::new(&vad_model.to_string_lossy(), vad_params).map_err(|error| {
            t!(
                "error.whisper_load",
                path = vad_model.display(),
                error = error
            )
            .to_string()
        })?;

    let mut preview_language = None;
    run_capture(transcript, stop, settings, |audio_16k, preview| {
        if !preview {
            preview_language = None;
        }
        if preview_language.is_none() && !contains_voice(&mut vad, audio_16k, settings)? {
            return Ok(None);
        }

        let (japanese, text) =
            transcribe_whisper(&mut whisper, audio_16k, settings, preview, preview_language)?;
        if preview {
            preview_language = Some(japanese);
        }
        Ok(Some((japanese, text)))
    })
}

fn listen_tinyasr(
    transcript: &mut Transcript,
    stop: &AtomicBool,
    settings: WhisperSettings,
) -> Result<(), String> {
    let spanish_path = tinyasr_model_path(SPANISH_MODEL);
    let japanese_path = tinyasr_model_path(JAPANESE_MODEL);
    let vad_path = tinyasr_model_path(VAD_MODEL);
    let lid_path = tinyasr_model_path(LID_MODEL);

    let mut spanish = tinyasr::Models::load_file(&spanish_path, &vad_path).map_err(|error| {
        t!(
            "error.tinyasr_load",
            path = spanish_path.display(),
            error = error
        )
        .to_string()
    })?;
    let mut japanese = tinyasr::Models::load_file(&japanese_path, &vad_path).map_err(|error| {
        t!(
            "error.tinyasr_load",
            path = japanese_path.display(),
            error = error
        )
        .to_string()
    })?;
    let vad = std::fs::read(&vad_path)
        .map_err(|error| t!("error.open", path = vad_path.display(), error = error).to_string())?;
    let mut lid = tinyasr::lid::Model::from_file(&lid_path).map_err(|error| {
        t!(
            "error.tinyasr_load",
            path = lid_path.display(),
            error = error
        )
        .to_string()
    })?;
    lid.set_vad(&vad).map_err(|error| {
        t!(
            "error.tinyasr_load",
            path = vad_path.display(),
            error = error
        )
        .to_string()
    })?;

    spanish.set_threads(settings.threads as usize);
    japanese.set_threads(settings.threads as usize);
    lid.set_threads(settings.threads as usize);

    if settings.live_transcription {
        listen_tinyasr_stream(transcript, stop, settings, &spanish, &japanese, &lid)
    } else {
        run_capture(transcript, stop, settings, |audio_16k, _| {
            transcribe_tinyasr(&spanish, &japanese, &lid, audio_16k, settings).map(Some)
        })
    }
}

struct AutoLanguageBuffer {
    pre_roll: VecDeque<f32>,
    onset: Vec<f32>,
    frame_buf: Vec<f32>,
    loud_frames: usize,
    silent_frames: usize,
    settings: WhisperSettings,
}

impl AutoLanguageBuffer {
    fn new(settings: WhisperSettings) -> Self {
        Self {
            pre_roll: VecDeque::with_capacity(AUTO_PREROLL_SAMPLES),
            onset: Vec::new(),
            frame_buf: Vec::new(),
            loud_frames: 0,
            silent_frames: 0,
            settings,
        }
    }

    fn reset(&mut self) {
        self.pre_roll.clear();
        self.onset.clear();
        self.frame_buf.clear();
        self.loud_frames = 0;
        self.silent_frames = 0;
    }

    /// Skip idle audio. Fixed languages can start on the first loud frame.
    fn push(&mut self, samples_16k: &[f32]) -> Option<Vec<f32>> {
        self.frame_buf.extend_from_slice(samples_16k);

        while self.frame_buf.len() >= STREAM_FRAME_SAMPLES {
            let frame: Vec<f32> = self.frame_buf.drain(..STREAM_FRAME_SAMPLES).collect();
            let is_loud = rms(&frame) as f64 > self.settings.speech_threshold;

            if self.onset.is_empty() {
                if !is_loud {
                    let excess =
                        (self.pre_roll.len() + frame.len()).saturating_sub(AUTO_PREROLL_SAMPLES);
                    self.pre_roll.drain(..excess);
                    self.pre_roll.extend(frame);
                    continue;
                }

                self.onset.extend(self.pre_roll.drain(..));
            }

            self.onset.extend_from_slice(&frame);

            if is_loud {
                self.loud_frames += 1;
                self.silent_frames = 0;
            } else {
                self.silent_frames += 1;
            }

            let elapsed_ms = |frames: usize| (frames * STREAM_FRAME_MS) as f64;
            let speech_ms = elapsed_ms(self.loud_frames);
            let ended = elapsed_ms(self.silent_frames) >= self.settings.end_of_speech_ms;

            if ended && speech_ms < self.settings.min_speech_ms {
                self.reset();
                continue;
            }

            let enough_speech = self.settings.language != SpeechLanguage::Auto
                || speech_ms >= AUTO_DETECT_SPEECH_MS.max(self.settings.min_speech_ms);

            if enough_speech || ended {
                let audio = std::mem::take(&mut self.onset);
                self.loud_frames = 0;
                self.silent_frames = 0;
                return Some(audio);
            }

            if self.onset.len() >= MAX_AUTO_ONSET_SAMPLES {
                self.reset();
            }
        }

        None
    }
}

fn new_tinyasr_session<'m>(
    spanish: &'m tinyasr::Models,
    japanese: &'m tinyasr::Models,
    lang: &'static str,
    settings: WhisperSettings,
) -> Result<tinyasr::Session<'m>, String> {
    let model = if lang == "ja" { japanese } else { spanish };
    let options = tinyasr::Options {
        beam: settings.beam_size as usize,
        // Keep the fastest refresh interval for greedy decoding on multicore CPUs.
        low_cpu: settings.threads == 1. || settings.beam_size > 1.,
        ..Default::default()
    };

    tinyasr::Session::new(model, lang, options)
        .map_err(|error| t!("error.tinyasr_failed", error = error).to_string())
}

fn handle_session_events(
    transcript: &mut Transcript,
    lang: &str,
    session_events: Vec<tinyasr::Event>,
) -> bool {
    let mut committed = false;
    let mut pending = None;
    for event in session_events {
        match event {
            tinyasr::Event::Commit(words) => {
                transcript.commit(lang == "ja", &join_words(words));
                committed = true;
                pending = None;
            }
            tinyasr::Event::Partial { open, tail } => pending = Some((open, tail)),
            tinyasr::Event::Replace(_) | tinyasr::Event::Eou { .. } => {}
        }
    }

    // A buffered onset can yield several revisions in a single push.
    if let Some((open, tail)) = pending {
        if !open.is_empty() || !tail.is_empty() {
            transcript.partial(lang == "ja", &join_words(open.into_iter().chain(tail)));
            return false;
        }
        transcript.discard();
        return committed;
    }
    false
}

fn listen_tinyasr_stream(
    transcript: &mut Transcript,
    stop: &AtomicBool,
    settings: WhisperSettings,
    spanish: &tinyasr::Models,
    japanese: &tinyasr::Models,
    lid: &tinyasr::lid::Model,
) -> Result<(), String> {
    let mut active = None;
    let (audio_sender, audio) = mpsc::channel();
    let (_microphone, sample_rate) = open_microphone(audio_sender)?;
    let chunk_len = (sample_rate as usize * STREAM_FRAME_MS / 1000).max(1);
    let mut pending = Vec::new();
    let mut auto_buffer = AutoLanguageBuffer::new(settings);
    let mut quiet_ms = 0;
    let mut turn_ms = 0;

    let _ = transcript.events.try_send(StreamerEvent::Listening);

    while !stop.load(Ordering::Relaxed) {
        let samples = match audio.recv_timeout(Duration::from_millis(200)) {
            Ok(samples) => samples,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(t!("error.mic_stopped").to_string());
            }
        };

        pending.extend_from_slice(&samples);
        let consumed = pending.len() / chunk_len * chunk_len;
        for chunk in pending[..consumed].chunks_exact(chunk_len) {
            let mut audio_16k = resample(chunk, sample_rate, SAMPLE_RATE);
            if active.is_none() {
                let Some(onset) = auto_buffer.push(&audio_16k) else {
                    continue;
                };
                audio_16k = onset;
                let lang = match settings.language {
                    SpeechLanguage::Auto => {
                        let Some((detected, _)) = lid.detect(&audio_16k, &["es", "ja"]) else {
                            continue;
                        };
                        if detected == "ja" { "ja" } else { "es" }
                    }
                    language => language.id(),
                };
                active = Some((
                    lang,
                    new_tinyasr_session(spanish, japanese, lang, settings)?,
                ));
            }

            let Some((lang, session)) = &mut active else {
                continue;
            };
            for frame in audio_16k.chunks(STREAM_FRAME_SAMPLES) {
                if rms(frame) as f64 > settings.speech_threshold {
                    quiet_ms = 0;
                    turn_ms += STREAM_FRAME_MS;
                } else if turn_ms > 0 {
                    quiet_ms += STREAM_FRAME_MS;
                    turn_ms += STREAM_FRAME_MS;
                }
            }
            let ended = handle_session_events(transcript, lang, session.push(&audio_16k));
            // Respect the configured pause even when the model waits longer for a turn to end.
            if ended
                || quiet_ms as f64 >= settings.end_of_speech_ms
                || turn_ms as f64 >= settings.max_segment_ms
            {
                if !ended {
                    handle_session_events(transcript, lang, session.finish());
                    transcript.discard();
                }
                active = None;
                quiet_ms = 0;
                turn_ms = 0;
            }
        }
        pending.drain(..consumed);
    }

    Ok(())
}

fn run_capture(
    transcript: &mut Transcript,
    stop: &AtomicBool,
    settings: WhisperSettings,
    mut recognize: impl FnMut(&[f32], bool) -> Result<Option<(bool, String)>, String>,
) -> Result<(), String> {
    let (audio_sender, audio) = mpsc::channel();
    let (_microphone, sample_rate) = open_microphone(audio_sender)?;
    let mut segmenter = SpeechSegmenter::new(sample_rate, settings);
    let mut next_preview_ms = WHISPER_PREVIEW_MS;

    let _ = transcript.events.try_send(StreamerEvent::Listening);

    while !stop.load(Ordering::Relaxed) {
        let samples = match audio.recv_timeout(Duration::from_millis(200)) {
            Ok(samples) => samples,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(t!("error.mic_stopped").to_string());
            }
        };

        // Always process completed sentences first. Never queue a preview per missed interval.
        for samples in std::iter::once(samples).chain(audio.try_iter()) {
            for sentence in segmenter.push(&samples) {
                if stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let _ = transcript.events.try_send(StreamerEvent::Processing);
                let audio_16k = resample(&sentence, sample_rate, SAMPLE_RATE);
                if let Some((japanese, text)) = recognize(&audio_16k, false)? {
                    transcript.commit(japanese, &text);
                } else {
                    transcript.discard();
                }
                next_preview_ms = WHISPER_PREVIEW_MS;
                let _ = transcript.events.try_send(StreamerEvent::Listening);
            }
        }

        let speech_ms = segmenter.loud_frames * FRAME_MS;
        if settings.live_transcription
            && segmenter.silent_frames == 0
            && speech_ms >= next_preview_ms
            && speech_ms as f64 >= settings.min_speech_ms
        {
            let started = Instant::now();
            let audio_16k = resample(&segmenter.sentence, sample_rate, SAMPLE_RATE);
            if let Some((japanese, text)) = recognize(&audio_16k, true)? {
                transcript.partial(japanese, &text);
            }
            // Leave room for the final pass on machines where previews take longer.
            let cost_ms = started.elapsed().as_millis() as usize;
            next_preview_ms = speech_ms + WHISPER_PREVIEW_MS.max(2 * cost_ms);
        }
    }

    Ok(())
}

fn open_microphone(sender: Sender<Vec<f32>>) -> Result<(cpal::Stream, u32), String> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or_else(|| t!("error.mic_missing").to_string())?;

    let config = device
        .default_input_config()
        .map_err(|error| t!("error.mic_config", error = error).to_string())?;

    let sample_rate = config.sample_rate();

    let stream = match config.sample_format() {
        SampleFormat::F32 => build_stream::<f32>(&device, config.into(), sender),
        SampleFormat::I16 => build_stream::<i16>(&device, config.into(), sender),
        SampleFormat::I32 => build_stream::<i32>(&device, config.into(), sender),
        other => return Err(t!("error.mic_format", format = other).to_string()),
    }?;

    stream
        .play()
        .map_err(|error| t!("error.mic_start", error = error).to_string())?;

    Ok((stream, sample_rate))
}

fn build_stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    sender: Sender<Vec<f32>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;

    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                let mono = data
                    .chunks(channels)
                    .map(|frame| {
                        let sum: f32 = frame.iter().map(|sample| sample.to_sample::<f32>()).sum();
                        sum / channels as f32
                    })
                    .collect();

                let _ = sender.send(mono);
            },
            |error| eprintln!("Microphone error: {error}"),
            None,
        )
        .map_err(|error| t!("error.mic_open", error = error).to_string())
}

fn resample(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate || samples.is_empty() {
        return samples.to_vec();
    }

    let output_len = samples.len() as u64 * to_rate as u64 / from_rate as u64;
    let step = from_rate as f64 / to_rate as f64;

    (0..output_len as usize)
        .map(|index| {
            let position = index as f64 * step;
            let before = position.floor() as usize;
            let after = (before + 1).min(samples.len() - 1);
            let weight = (position - before as f64) as f32;

            samples[before] * (1.0 - weight) + samples[after] * weight
        })
        .collect()
}

struct SpeechSegmenter {
    frame_len: usize,
    pending: Vec<f32>,
    sentence: Vec<f32>,
    loud_frames: usize,
    silent_frames: usize,
    settings: WhisperSettings,
}

impl SpeechSegmenter {
    fn new(sample_rate: u32, settings: WhisperSettings) -> Self {
        Self {
            frame_len: sample_rate as usize * FRAME_MS / 1000,
            pending: Vec::new(),
            sentence: Vec::new(),
            loud_frames: 0,
            silent_frames: 0,
            settings,
        }
    }

    fn push(&mut self, samples: &[f32]) -> Vec<Vec<f32>> {
        self.pending.extend_from_slice(samples);

        let mut finished = Vec::new();

        while self.pending.len() >= self.frame_len {
            let frame: Vec<f32> = self.pending.drain(..self.frame_len).collect();

            if let Some(sentence) = self.push_frame(&frame) {
                finished.push(sentence);
            }
        }

        finished
    }

    fn push_frame(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        let is_loud = rms(frame) as f64 > self.settings.speech_threshold;

        if self.sentence.is_empty() && !is_loud {
            return None;
        }

        self.sentence.extend_from_slice(frame);

        if is_loud {
            self.loud_frames += 1;
            self.silent_frames = 0;
        } else {
            self.silent_frames += 1;
        }

        let elapsed_ms = |frames: usize| (frames * FRAME_MS) as f64;

        let paused = elapsed_ms(self.silent_frames) >= self.settings.end_of_speech_ms;
        let too_long =
            elapsed_ms(self.sentence.len() / self.frame_len) >= self.settings.max_segment_ms;

        if !paused && !too_long {
            return None;
        }

        let was_speech = elapsed_ms(self.loud_frames) >= self.settings.min_speech_ms;
        let sentence = std::mem::take(&mut self.sentence);

        self.loud_frames = 0;
        self.silent_frames = 0;

        was_speech.then_some(sentence)
    }
}

fn rms(frame: &[f32]) -> f32 {
    let energy: f32 = frame.iter().map(|sample| sample * sample).sum();

    (energy / frame.len() as f32).sqrt()
}

fn contains_voice(
    vad: &mut WhisperVadContext,
    audio: &[f32],
    settings: WhisperSettings,
) -> Result<bool, String> {
    let mut params = WhisperVadParams::new();
    params.set_threshold(settings.voice_threshold as f32);
    params.set_min_speech_duration(settings.min_speech_ms as i32);

    vad.segments_from_samples(params, audio)
        .map(|segments| segments.num_segments() > 0)
        .map_err(|error| t!("error.whisper_failed", error = error).to_string())
}

fn sounds_japanese(
    whisper: &mut WhisperState,
    audio: &[f32],
    threads: usize,
) -> Result<bool, whisper_rs::WhisperError> {
    whisper.pcm_to_mel(audio, threads)?;

    let (_, probabilities) = whisper.lang_detect(0, threads)?;

    let probability_of = |language: &str| {
        whisper_rs::get_lang_id(language)
            .and_then(|id| probabilities.get(id as usize).copied())
            .unwrap_or(0.0)
    };

    Ok(probability_of("ja") > probability_of("es"))
}

fn transcribe_whisper(
    whisper: &mut WhisperState,
    audio: &[f32],
    settings: WhisperSettings,
    preview: bool,
    preview_language: Option<bool>,
) -> Result<(bool, String), String> {
    let threads = settings.threads as usize;
    let whisper_error =
        |error: whisper_rs::WhisperError| t!("error.whisper_failed", error = error).to_string();

    let is_japanese = match (settings.language, preview_language) {
        (SpeechLanguage::Japanese, _) => true,
        (SpeechLanguage::Spanish, _) => false,
        (SpeechLanguage::Auto, Some(japanese)) => japanese,
        (SpeechLanguage::Auto, None) => {
            sounds_japanese(whisper, audio, threads).map_err(whisper_error)?
        }
    };

    let beam_size = if preview {
        1
    } else {
        settings.beam_size as i32
    };
    let strategy = match beam_size {
        1 => SamplingStrategy::Greedy { best_of: 1 },
        beam_size => SamplingStrategy::BeamSearch {
            beam_size,
            patience: -1.0,
        },
    };

    let mut params = FullParams::new(strategy);
    params.set_n_threads(threads as i32);
    params.set_language(Some(if is_japanese { "ja" } else { "es" }));
    params.set_no_context(true);
    params.set_suppress_blank(true);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);

    if preview {
        params.set_single_segment(true);
        params.set_no_timestamps(true);
        params.set_temperature_inc(0.);
        // Bound repeated tokens on incomplete audio. The final pass has no token cap.
        let seconds = audio.len().div_ceil(SAMPLE_RATE as usize);
        params.set_max_tokens((seconds * 12 + 8) as i32);
        // Whisper encodes 50 positions/s. Leave a second of padding for the unfinished word.
        let positions = audio.len().div_ceil(SAMPLE_RATE as usize / 50) + 50;
        params.set_audio_ctx(positions.next_multiple_of(256).min(1500) as i32);
    }

    whisper.full(params, audio).map_err(whisper_error)?;

    let text: String = whisper
        .as_iter()
        .filter_map(|segment| segment.to_str_lossy().ok().map(|text| text.into_owned()))
        .collect();

    Ok((is_japanese, text))
}

fn transcribe_tinyasr(
    spanish: &tinyasr::Models,
    japanese: &tinyasr::Models,
    lid: &tinyasr::lid::Model,
    audio: &[f32],
    settings: WhisperSettings,
) -> Result<(bool, String), String> {
    let language = match settings.language {
        SpeechLanguage::Japanese => "ja",
        SpeechLanguage::Spanish => "es",
        SpeechLanguage::Auto => match lid.detect(audio, &["es", "ja"]) {
            Some((language, _)) if language == "ja" => "ja",
            _ => "es",
        },
    };
    let model = if language == "ja" { japanese } else { spanish };
    let mut transcription =
        tinyasr::Transcription::new(model, language, settings.beam_size as usize)
            .map_err(|error| t!("error.tinyasr_failed", error = error).to_string())?;
    transcription.push(audio);
    transcription.finish();

    let text = join_words(transcription.flatten());

    Ok((language == "ja", text))
}

fn join_words(words: impl IntoIterator<Item = tinyasr::Word>) -> String {
    words.into_iter().fold(String::new(), |mut text, word| {
        if !word.join && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&word.text);
        text
    })
}

fn build_original(is_japanese: bool, text: &str) -> Translation {
    if is_japanese {
        let lines = text.lines().map(furigana::annotate).collect();

        Translation::Japanese(lines)
    } else {
        Translation::Spanish(text.to_string())
    }
}

fn translate_sentence(original: Translation) -> Subtitle {
    let direction = match original {
        Translation::Japanese(_) => Direction::JapaneseToSpanish,
        Translation::Spanish(_) => Direction::SpanishToJapanese,
    };
    let translation = translate::translate(&original.plain_text(), direction);
    Subtitle {
        original,
        translation,
    }
}

fn is_known_hallucination(text: &str) -> bool {
    KNOWN_HALLUCINATIONS
        .iter()
        .any(|phrase| text.contains(phrase))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 16_000;

    fn tone(milliseconds: usize) -> Vec<f32> {
        let len = RATE as usize * milliseconds / 1000;

        (0..len)
            .map(|index| (index as f32 * 0.05).sin() * 0.3)
            .collect()
    }

    fn silence(milliseconds: usize) -> Vec<f32> {
        vec![0.0; RATE as usize * milliseconds / 1000]
    }

    #[test]
    fn a_pause_ends_the_sentence() {
        let mut segmenter = SpeechSegmenter::new(RATE, WhisperSettings::default());

        assert!(segmenter.push(&silence(500)).is_empty());
        assert!(segmenter.push(&tone(1000)).is_empty());

        let sentences = segmenter.push(&silence(1000));

        assert_eq!(sentences.len(), 1);
    }

    #[test]
    fn short_noises_are_ignored() {
        let mut segmenter = SpeechSegmenter::new(RATE, WhisperSettings::default());

        segmenter.push(&tone(100));

        assert!(segmenter.push(&silence(1000)).is_empty());
    }

    #[test]
    fn resampling_keeps_the_duration() {
        let one_second_at_48k = vec![0.5; 48_000];

        let resampled = resample(&one_second_at_48k, 48_000, RATE);

        assert_eq!(resampled.len(), RATE as usize);
        assert!(resampled.iter().all(|sample| (sample - 0.5).abs() < 1e-6));
    }

    #[test]
    fn auto_language_buffer_waits_for_speech_and_ignores_short_noises() {
        let mut buffer = AutoLanguageBuffer::new(WhisperSettings::default());

        assert!(buffer.push(&silence(1500)).is_none());

        buffer.push(&tone(100));
        assert!(buffer.push(&silence(1000)).is_none());

        assert!(buffer.push(&tone(900)).is_some());
    }
}
