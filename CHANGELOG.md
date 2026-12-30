# Changelog

**English** | [Español](CHANGELOG.es.md) | [日本語](CHANGELOG.ja.md)

All notable changes to KanniChan are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [0.6.0] - 2026-12-30

### Added

- Choose between Whisper and TinyASR in Settings for Streamer and Overlay modes. Whisper remains the default. TinyASR runs on the CPU and requires a download of about 77 MB.
- Turn on “Live transcription” with either engine to see text as you speak. The text may change until you finish the sentence. KanniChan translates each completed sentence in the background while it keeps listening.

### Changed

- The app and OBS receive subtitles as soon as the text changes. If the previous sentence’s translation arrives while you’re speaking, it appears alongside the original without replacing the sentence in progress.

## [0.5.0] - 2026-12-11

### Changed

- Translation now uses Tencent's new Hy-MT3 models (Hy-MT3-7B and Hy-MT3-1.8B), with fewer mistranslations and omissions. On the first start after updating, the setup wizard downloads the new model; the size you had chosen is kept.

## [0.4.0] - 2026-11-16

### Added

- New "Your voice's language" setting: if you always speak the same language, Whisper skips detecting it and does half the work per sentence.

### Changed

- Lighter on games while streaming: Whisper uses flash attention, KanniChan runs at below-normal priority on Windows, and the Streamer view no longer redraws when nothing changes.
- Ollama, when KanniChan starts it, keeps the model loaded instead of reloading it after 5 idle minutes, and reserves memory for a short context and a single request.

### Fixed

- With the HY-MT1.5-1.8B model selected, KanniChan no longer opens the setup wizard on every start as if the model were missing.

## [0.3.0] - 2026-11-15

### Added

- Overlay mode: shows the subtitles on top of the screen, without OBS, for screen sharing on Discord. The screen they appear on is chosen in Settings.
- Automatic updates on Windows: KanniChan tells you when a new version is out and updates with one button. The download is verified before it is installed.
- This changelog, in English, Spanish and Japanese. Each version's release notes on GitHub come from it.

## [0.2.0] - 2026-11-14

### Added

- Configurable subtitle style: size, outline, text color, outline color and furigana. Changes show up in OBS right away.
- Voice detection with Silero VAD: claps, knocks and background noise no longer turn into text. New "Voice detection" setting.
- Configurable install folder for the components, in the setup wizard and in Settings.

## [0.1.0] - 2026-11-13

### Added

- Local Spanish ⇄ Japanese translator through Ollama, with Hunyuan-MT 7B or HY-MT 1.5 1.8B.
- Japanese always shown with furigana.
- Text to speech with VOICEVOX (Japanese, with a choice of voices) and Piper (Spanish).
- Streamer mode: speech recognition with Whisper, translation and subtitles for OBS as a browser source.
- Setup wizard for the dependencies on first launch and in Settings.
- Interface in Spanish, English and Japanese, following the system language.
- Windows builds for NVIDIA (CUDA) and AMD (Vulkan). The CUDA runtime is downloaded from NVIDIA instead of being bundled.

[0.6.0]: https://github.com/CrawKatt/KanniChan/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/CrawKatt/KanniChan/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/CrawKatt/KanniChan/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/CrawKatt/KanniChan/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/CrawKatt/KanniChan/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/CrawKatt/KanniChan/releases/tag/v0.1.0
