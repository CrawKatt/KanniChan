# KanniChan

Local Spanish ⇄ Japanese translator for desktop, made for streamers and content creators. Everything runs on your own machine: no accounts, no cloud services, no API keys.

## Features

- **Translator**: Spanish ⇄ Japanese translation with Hy-MT3 7B or Hy-MT3 1.8B through Ollama. Japanese is always shown with furigana.
- **Text to speech**: VOICEVOX for Japanese, with a choice of voices, and Piper for Spanish.
- **Streamer mode**: listens to your microphone with Whisper or TinyASR (configurable in Settings), translates what you say and shows it as subtitles in OBS through a browser source. Size, colors, outline and furigana are configurable.
- **Overlay mode**: the same subtitles on top of your screen, without OBS, for screen sharing on Discord.
- **Live transcription**: enable it in Settings for Whisper or TinyASR to see words as you speak in either mode. Translation starts when each sentence ends. Pick a fixed spoken language to skip automatic detection.
- **Voice detection**: Silero VAD keeps claps, knocks and background noise from turning into text.
- **Setup wizard**: downloads and installs every dependency from its official source on first launch, into a folder you can choose.
- **Automatic updates** on Windows.
- Interface in English, Spanish and Japanese, following the system language.

## Download

Get the latest version from [Releases](https://github.com/CrawKatt/KanniChan/releases):

- `kannichan-windows-nvidia.exe` for NVIDIA GPUs (CUDA).
- `kannichan-windows-amd.exe` for AMD GPUs (Vulkan for Whisper, ROCm for Ollama).

Run it and the setup wizard takes care of the rest.

## Building from source

You need a recent stable Rust toolchain, plus the CUDA Toolkit for the NVIDIA build or the Vulkan SDK for the AMD one.

```bash
# NVIDIA
cargo build --release

# AMD or any Vulkan GPU
cargo build --release --no-default-features --features vulkan
```

## Changelog

See [CHANGELOG.md](CHANGELOG.md) ([Español](CHANGELOG.es.md) | [日本語](CHANGELOG.ja.md)).

## Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- Committers and reviewers: [CrawKatt](https://github.com/CrawKatt)
- Approvers: [CrawKatt](https://github.com/CrawKatt)

Only binaries built by GitHub Actions from this repository's source are signed.

## Privacy policy

Translation, speech recognition and text to speech run entirely on your computer. Your voice, your text and your translations never leave it.

KanniChan only connects to the internet for these tasks:

- **Updates**: on Windows it asks the GitHub API (`api.github.com`) for the latest release, and downloads it from `github.com` when you choose to update.
- **Setup wizard**: when you install the components, it downloads them from their official sources: Ollama, VOICEVOX and Piper from `github.com`, the Whisper, TinyASR, voice and translation models from `huggingface.co`, and the CUDA runtime from `developer.download.nvidia.com`.

No other information is sent to any other networked system, and KanniChan collects no telemetry.

## License

KanniChan is released under the [MIT License](LICENSE). The components the setup wizard downloads (Ollama, the translation models, Whisper, TinyASR, VOICEVOX, Piper and the CUDA runtime) keep their own licenses.

## Sponsored by Realistic Node

Host your own Minecraft server with RealisticNode! Use code **CRAWKATT** at checkout to get a discount and support the development of KanniChan.

[![RealisticNode](https://media.forgecdn.net/attachments/description/1764034/description_61155c4d-0936-4e72-8f35-780a70efa70d.png)](https://realisticnode.com/crawkatt)
