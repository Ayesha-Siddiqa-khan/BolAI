# BOL AI — بول اے آئی

BOL AI is an open-source desktop app for local speech-to-text and voice typing. Use a keyboard shortcut to dictate into another app, or import an audio file into History for transcription.

## Get started

Check [BOL AI Releases](https://github.com/Ayesha-Siddiqa-khan/BolAI/releases) for installers. To run the current source, follow the platform requirements and setup steps in [BUILD.md](BUILD.md).

1. Launch BOL AI and grant microphone access. On macOS, grant Accessibility access for global shortcuts and pasting.
2. Open **Models**, download a speech model, and select it.
3. Set your shortcut in **General**. Hold it while speaking, or tap it to start and stop, depending on the shortcut mode.

## Models and privacy

Speech recognition runs on your computer after the model and its runtime are installed. First-time downloads require an internet connection. Optional cloud post-processing sends transcript text to the provider you configure.

The **Recommended Urdu Models** section includes Indic Lekhan Urdu INT8, ESPnet Urdu ASR Conformer, Indic Transcribe Core ONNX, and IndicConformer Urdu ONNX. On Windows x64, BOL AI installs the runtime from the Models page. Models run under their own licence terms, shown before download.

- [Development status](docs/BOL_AI_DEVELOPMENT_STATUS.md)
- [Model inventory](docs/BOL_AI_MODEL_INVENTORY.md)
- [Model and runtime integration guide](docs/BOL_AI_MODEL_INTEGRATION_GUIDE.md)
- [Third-party licences](docs/BOL_AI_THIRD_PARTY_LICENCES.md)

## Command line

Use the `bolai` executable. Run `bolai --help` for the full list of options.

```bash
bolai --toggle-transcription
bolai --toggle-post-process
bolai --cancel
bolai --start-hidden
bolai --list-models
bolai --transcribe-file recording.wav --json
```

The recording and cancellation commands control a running instance. File transcription accepts a 16 kHz, mono, 16-bit PCM WAV and uses an installed model.

## Troubleshooting

- **Microphone or shortcuts.** Check the operating system's microphone permissions and confirm the input device in **General**. On macOS, check Accessibility permissions as well.
- **Windows paste.** An elevated application may reject input from BOL AI. The text remains available in **History**.
- **Linux on Wayland.** Paste and global-shortcut support depend on the compositor. Bind `bolai --toggle-transcription` through the compositor if needed. [Linux build and troubleshooting guide](BUILD.md#troubleshooting)
- **Application logs.** Open **Advanced** and enable debug mode with **Ctrl+Shift+D** on Windows or Linux, or **Cmd+Shift+D** on macOS.
- **Model installation.** Expand the model details to inspect the licence, storage location, and installation status. Use the storage controls in **Advanced** to select another folder.

## Contribute

Read the [contribution guide](CONTRIBUTING.md) and [translation guide](CONTRIBUTING_TRANSLATIONS.md). Use the [BOL AI issue tracker](https://github.com/Ayesha-Siddiqa-khan/BolAI/issues) to report bugs or propose improvements.

## Licence and attribution

BOL AI is distributed under the [MIT License](LICENSE). It is an independent fork of [Handy](https://github.com/cjpais/Handy) by CJ Pais. The original copyright notice and MIT terms are included in `LICENSE`. BOL AI uses its own name, branding, application identifier (`com.bolai.desktop`), and executable (`bolai`).
