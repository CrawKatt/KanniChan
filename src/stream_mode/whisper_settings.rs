use serde_json::{Value, json};

use crate::app::preferences::Preferences;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SpeechEngine {
    #[default]
    Whisper,
    TinyAsr,
}

impl SpeechEngine {
    pub const ALL: [SpeechEngine; 2] = [SpeechEngine::Whisper, SpeechEngine::TinyAsr];

    pub fn selected() -> Self {
        Preferences::load().speech_engine
    }

    pub fn id(self) -> &'static str {
        match self {
            SpeechEngine::Whisper => "whisper",
            SpeechEngine::TinyAsr => "tinyasr",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|engine| engine.id() == id)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            SpeechEngine::Whisper => "Whisper",
            SpeechEngine::TinyAsr => "TinyASR",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct WhisperSettings {
    pub speech_threshold: f64,
    pub voice_threshold: f64,
    pub end_of_speech_ms: f64,
    pub min_speech_ms: f64,
    pub max_segment_ms: f64,
    pub threads: f64,
    pub beam_size: f64,
    pub language: SpeechLanguage,
    pub live_transcription: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum SpeechLanguage {
    #[default]
    Auto,
    Spanish,
    Japanese,
}

impl SpeechLanguage {
    pub const ALL: [SpeechLanguage; 3] = [
        SpeechLanguage::Auto,
        SpeechLanguage::Spanish,
        SpeechLanguage::Japanese,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SpeechLanguage::Auto => "auto",
            SpeechLanguage::Spanish => "es",
            SpeechLanguage::Japanese => "ja",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.id() == id)
    }
}

impl Default for WhisperSettings {
    fn default() -> Self {
        Self {
            speech_threshold: 0.015,
            voice_threshold: 0.5,
            end_of_speech_ms: 700.,
            min_speech_ms: 300.,
            max_segment_ms: 12_000.,
            threads: 4.,
            beam_size: 1.,
            language: SpeechLanguage::Auto,
            live_transcription: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Field {
    SpeechThreshold,
    VoiceThreshold,
    EndOfSpeech,
    MinSpeech,
    MaxSegment,
    Threads,
    BeamSize,
}

impl Field {
    pub const ALL: [Field; 7] = [
        Field::SpeechThreshold,
        Field::VoiceThreshold,
        Field::EndOfSpeech,
        Field::MinSpeech,
        Field::MaxSegment,
        Field::Threads,
        Field::BeamSize,
    ];

    pub fn applies_to(self, engine: SpeechEngine) -> bool {
        match self {
            Field::VoiceThreshold => engine == SpeechEngine::Whisper,
            _ => true,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Field::SpeechThreshold => "speech_threshold",
            Field::VoiceThreshold => "voice_threshold",
            Field::EndOfSpeech => "end_of_speech_ms",
            Field::MinSpeech => "min_speech_ms",
            Field::MaxSegment => "max_segment_ms",
            Field::Threads => "threads",
            Field::BeamSize => "beam_size",
        }
    }

    /// Minimum, maximum and the step of the input's arrows.
    pub fn range(self) -> (f64, f64, f64) {
        match self {
            Field::SpeechThreshold => (0.005, 0.2, 0.005),
            Field::VoiceThreshold => (0.1, 0.9, 0.05),
            Field::EndOfSpeech => (200., 3_000., 100.),
            Field::MinSpeech => (100., 2_000., 100.),
            Field::MaxSegment => (2_000., 30_000., 1_000.),
            Field::Threads => (1., max_threads(), 1.),
            Field::BeamSize => (1., 8., 1.),
        }
    }

    pub fn get(self, settings: &WhisperSettings) -> f64 {
        match self {
            Field::SpeechThreshold => settings.speech_threshold,
            Field::VoiceThreshold => settings.voice_threshold,
            Field::EndOfSpeech => settings.end_of_speech_ms,
            Field::MinSpeech => settings.min_speech_ms,
            Field::MaxSegment => settings.max_segment_ms,
            Field::Threads => settings.threads,
            Field::BeamSize => settings.beam_size,
        }
    }

    pub fn is_fractional(self) -> bool {
        matches!(self, Field::SpeechThreshold | Field::VoiceThreshold)
    }

    /// Out-of-range values are clamped; everything but the threshold is whole.
    pub fn set(self, settings: &mut WhisperSettings, value: f64) {
        let (min, max, _) = self.range();
        let value = value.clamp(min, max);
        let value = if self.is_fractional() {
            value
        } else {
            value.round()
        };

        let slot = match self {
            Field::SpeechThreshold => &mut settings.speech_threshold,
            Field::VoiceThreshold => &mut settings.voice_threshold,
            Field::EndOfSpeech => &mut settings.end_of_speech_ms,
            Field::MinSpeech => &mut settings.min_speech_ms,
            Field::MaxSegment => &mut settings.max_segment_ms,
            Field::Threads => &mut settings.threads,
            Field::BeamSize => &mut settings.beam_size,
        };

        *slot = value;
    }
}

fn max_threads() -> f64 {
    std::thread::available_parallelism()
        .map(|threads| threads.get() as f64)
        .unwrap_or(4.)
}

impl WhisperSettings {
    /// Missing or invalid fields keep their default, so older preference files still load.
    pub fn from_json(saved: &Value) -> Self {
        let mut settings = Self::default();

        for field in Field::ALL {
            if let Some(value) = saved[field.key()].as_f64() {
                field.set(&mut settings, value);
            }
        }

        settings.language = saved["language"]
            .as_str()
            .and_then(SpeechLanguage::from_id)
            .unwrap_or_default();

        settings.live_transcription = saved["live_transcription"]
            .as_bool()
            .unwrap_or(settings.live_transcription);

        settings
    }

    pub fn to_json(&self) -> Value {
        let mut saved = json!({});

        for field in Field::ALL {
            saved[field.key()] = json!(field.get(self));
        }

        saved["language"] = json!(self.language.id());
        saved["live_transcription"] = json!(self.live_transcription);

        saved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_round_trip_and_clamps_bad_values() {
        let mut settings = WhisperSettings::default();
        Field::EndOfSpeech.set(&mut settings, 950.4);

        assert_eq!(WhisperSettings::from_json(&settings.to_json()), settings);
        assert_eq!(settings.end_of_speech_ms, 950.);

        settings.language = SpeechLanguage::Japanese;
        settings.live_transcription = true;
        assert_eq!(WhisperSettings::from_json(&settings.to_json()), settings);

        let saved = json!({
            "speech_threshold": 9.0,
            "beam_size": "five",
            "language": "fr",
            "live_transcription": "yes",
        });
        let loaded = WhisperSettings::from_json(&saved);

        assert_eq!(loaded.speech_threshold, 0.2);
        assert_eq!(loaded.beam_size, WhisperSettings::default().beam_size);
        assert_eq!(loaded.language, SpeechLanguage::Auto);
        assert!(!loaded.live_transcription);
    }

    #[test]
    fn speech_engine_ids_round_trip_and_voice_threshold_is_whisper_only() {
        for engine in SpeechEngine::ALL {
            assert_eq!(SpeechEngine::from_id(engine.id()), Some(engine));
        }
        assert_eq!(SpeechEngine::from_id("unknown"), None);
        assert!(Field::VoiceThreshold.applies_to(SpeechEngine::Whisper));
        assert!(!Field::VoiceThreshold.applies_to(SpeechEngine::TinyAsr));
    }
}
