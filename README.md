# BOL AI — بول اے آئی

BOL AI is an open-source desktop app for local speech-to-text and voice typing. Use a keyboard shortcut to dictate into another app, or import an audio file into History for transcription.

## Get started

### Download or build

Look for an installer under **Assets** on [BOL AI Releases](https://github.com/Ayesha-Siddiqa-khan/BolAI/releases). If the release list is empty, build from source with the [platform prerequisites and build commands](BUILD.md). GitHub's **Code → Download ZIP** downloads the source code.

| Platform | Installer or bundle                                                                                                                     |
| -------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| Windows  | Run the setup `.exe` for your architecture. Its portable option keeps app data in a `Data` folder alongside the executable by default.  |
| macOS    | Open the `.dmg` for Apple silicon or Intel and drag BOL AI to **Applications**.                                                         |
| Linux    | Install the `.deb` on Debian or Ubuntu, install the `.rpm` on an RPM-based distribution, or make the `.AppImage` executable and run it. |

### First run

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

Use `bolai` from your shell if it is on `PATH`, or use the full path to the executable. On macOS, that is `"/Applications/BOL AI.app/Contents/MacOS/bolai"` for an app installed in **Applications**. In PowerShell, run `& "C:\path\to\bolai.exe" --help`. For Windows builds with no terminal output, use the [debug executable](BUILD.md#build-a-debug-executable-for-cli-output).

| Command or option                     | What it does                                                                                                                                                |
| ------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--toggle-transcription`              | Start or stop dictation in a running instance.                                                                                                              |
| `--toggle-post-process`               | Start or stop dictation with post-processing in a running instance.                                                                                         |
| `--cancel`                            | Cancel the current operation in a running instance.                                                                                                         |
| `--start-hidden`                      | Start with the main window hidden.                                                                                                                          |
| `--no-tray`                           | Start without a system tray icon.                                                                                                                           |
| `--debug`                             | Enable verbose diagnostic logging.                                                                                                                          |
| `--list-models`                       | List catalogue IDs and mark installed models.                                                                                                               |
| `--list-devices`                      | List compute devices and their indices for the built-in engine.                                                                                             |
| `-f <WAV>`, `--transcribe-file <WAV>` | Transcribe an audio file and exit. Requires a 16 kHz, mono, 16-bit PCM WAV and an installed model.                                                          |
| `--model <ID>`                        | Choose an installed built-in model for file transcription. For a managed Urdu model, select it in **Models** first and run the command without this option. |
| `--device-index <N>`                  | Choose a compute device for built-in transcribe.cpp models. Use an index from `--list-devices`.                                                             |
| `--repeat <N>`                        | Run file transcription N times. The result includes the fastest time.                                                                                       |
| `--json`                              | Print model listings or file transcription results as JSON.                                                                                                 |
| `-h`, `--help`                        | Show available options.                                                                                                                                     |

```bash
bolai --toggle-transcription
bolai --start-hidden --no-tray
bolai --list-models --json
bolai --transcribe-file recording.wav --json
```

You can import other audio formats through **History** in the desktop app. For a command-line WAV conversion with FFmpeg, use `ffmpeg -i input.mp3 -ac 1 -ar 16000 -c:a pcm_s16le recording.wav`.

On macOS and Linux, `SIGUSR2` also toggles dictation in a running BOL AI process. Use `bolai --toggle-post-process` across platforms. macOS additionally handles `SIGUSR1` for that action.

## Troubleshooting

- **Microphone or shortcuts.** Check the operating system's microphone permissions and confirm the input device in **General**. On macOS, check Accessibility permissions as well.
- **Windows paste.** An elevated application may reject input from BOL AI. The text remains available in **History**.
- **Linux on Wayland.** Paste and global-shortcut support depend on the compositor. Bind `bolai --toggle-transcription` through the compositor if needed. [Linux build and troubleshooting guide](BUILD.md#troubleshooting)
- **Application logs.** Enable debug mode with **Ctrl+Shift+D** on Windows or Linux, or **Cmd+Shift+D** on macOS, then use the log directory control in the debug settings.
- **Model installation.** Expand the model details to inspect the licence, storage location, and installation status. Use the storage controls in **Advanced** to select another folder.
- **Source build fails.** Match the first error in the build output to the [platform troubleshooting guide](BUILD.md#troubleshooting). When reporting it, include the operating system, the command you ran, and the relevant error. [BOL AI Issues](https://github.com/Ayesha-Siddiqa-khan/BolAI/issues)

## Contribute

Read the [contribution guide](CONTRIBUTING.md) and [translation guide](CONTRIBUTING_TRANSLATIONS.md). Use the [BOL AI issue tracker](https://github.com/Ayesha-Siddiqa-khan/BolAI/issues) to report bugs or propose improvements.

## Licence and attribution

BOL AI is distributed under the [MIT License](LICENSE). It is an independent fork of [Handy](https://github.com/cjpais/Handy) by CJ Pais. The original copyright notice and MIT terms are included in `LICENSE`. BOL AI uses its own name, branding, application identifier (`com.bolai.desktop`), and executable (`bolai`).
