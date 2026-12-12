# Build Instructions

This guide covers how to set up the development environment and build BOL AI from source across different platforms.

## Prerequisites

### All Platforms

- [Rust](https://rustup.rs/) (latest stable)
- [Bun](https://bun.sh/) package manager
- Git to clone the repository, or a source ZIP from GitHub
- [Tauri Prerequisites](https://tauri.app/start/prerequisites/)

### Platform-Specific Requirements

#### macOS

- Xcode Command Line Tools
- Install with: `xcode-select --install`

#### Windows

- Microsoft C++ Build Tools: Visual Studio 2019/2022 with C++ development
  tools, or Visual Studio Build Tools 2019/2022
- Microsoft Edge WebView2 Runtime, as described in the Tauri prerequisites above
- [CMake](https://cmake.org/download/) (must be on `PATH`):

  ```powershell
  winget install Kitware.CMake
  ```

- [Vulkan SDK](https://vulkan.lunarg.com/sdk/home) from LunarG — required to
  build the Vulkan GPU backend (`vulkan-shaders-gen` needs the SDK's headers
  and `glslc`):

  ```powershell
  winget install KhronosGroup.VulkanSDK
  ```

  Open a new terminal afterward so `VULKAN_SDK` is set.

> [!NOTE]
> Windows' 260-character path limit used to break the native Vulkan build in
> most checkouts. Since `transcribe-cpp` 0.1.3 the build works around it
> automatically (it compiles through a short NTFS junction — no admin rights
> or setup needed), so a normal checkout just builds. If you still hit
> path-limit errors, see
> [Windows build fails with path-limit errors](#windows-build-fails-with-path-limit-errors-msb3491--ftk1011--msb6003)
> in Troubleshooting.

#### Linux

- Build essentials
- ALSA development libraries
- Install with:

  ```bash
  # Ubuntu/Debian
  sudo apt update
  sudo apt install build-essential clang libclang-dev libevdev-dev libasound2-dev pkg-config libssl-dev libvulkan-dev vulkan-tools glslc spirv-headers glslang-tools libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libgtk-layer-shell0 libgtk-layer-shell-dev patchelf cmake libopenblas-dev

  # Fedora/RHEL
  sudo dnf groupinstall "Development Tools"
  sudo dnf install alsa-lib-devel pkgconf openssl-devel vulkan-devel glslc \
    clang clang-devel libevdev-devel \
    spirv-headers-devel spirv-tools-devel glslang \
    gtk3-devel webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel \
    gtk-layer-shell gtk-layer-shell-devel \
    cmake openblas-devel

  # Arch Linux
  sudo pacman -S base-devel clang libevdev shaderc spirv-headers glslang alsa-lib pkgconf openssl vulkan-devel \
    gtk3 webkit2gtk-4.1 libappindicator-gtk3 librsvg gtk-layer-shell \
    cmake blas-openblas
  ```

## Setup Instructions

### 1. Clone the Repository

```bash
git clone https://github.com/Ayesha-Siddiqa-khan/BolAI.git
cd BolAI
```

### 2. Install Dependencies

```bash
bun install
```

### 3. Restore the bundled voice activity model if it is missing

A normal checkout includes `src-tauri/resources/models/silero-vad-v6.2-F32.gguf`. If that file is missing, restore it before running a native build.

```bash
mkdir -p src-tauri/resources/models
curl -fL -o src-tauri/resources/models/silero-vad-v6.2-F32.gguf https://huggingface.co/handy-computer/silero-vad-v6.2-gguf/resolve/main/silero-vad-v6.2-F32.gguf
```

In PowerShell, use `New-Item -ItemType Directory -Force src-tauri/resources/models` for the folder and `curl.exe` for the same download. The app downloads speech recognition models separately through **Models** after launch.

### 4. Run in development mode

```bash
bun run tauri dev
```

### 5. Build an installer

```bash
bun run tauri build
```

Run the build on the target operating system for the commands below. Choose a specific format if you only need one installer.

| Platform                | Example build command                    | Default output folder                       |
| ----------------------- | ---------------------------------------- | ------------------------------------------- |
| Windows setup `.exe`    | `bun run tauri build`                    | `src-tauri/target/release/bundle/nsis/`     |
| macOS `.dmg`            | `bun run tauri build --bundles dmg`      | `src-tauri/target/release/bundle/dmg/`      |
| Debian or Ubuntu `.deb` | `bun run tauri build --bundles deb`      | `src-tauri/target/release/bundle/deb/`      |
| RPM-based Linux `.rpm`  | `bun run tauri build --bundles rpm`      | `src-tauri/target/release/bundle/rpm/`      |
| Linux AppImage          | `bun run tauri build --bundles appimage` | `src-tauri/target/release/bundle/appimage/` |

If `CARGO_TARGET_DIR` is set, look under its `release/bundle/` directory. When you pass `--target`, Cargo adds the target triple before `release/`.

Windows builds package NSIS by default. If only the installer template changed, run `bun run tauri bundle` with the same target directory, architecture, and build features to reuse the existing release binary.

### Build a debug executable for CLI output

```powershell
bun run tauri build --debug --no-bundle
& ".\src-tauri\target\debug\bolai.exe" --help
```

Use the executable in its build folder so it can find its resources and native libraries. For a release binary without an installer, run `bun run tauri build --no-bundle`.

### Run project checks

```bash
bun run lint
bun run format:check
bun run check:translations
cargo test --manifest-path src-tauri/Cargo.toml
```

For frontend-only development, run `bun run dev`. Use `bun run tauri dev` for features that need the desktop backend, including microphone input and model management.

### Reusing a local Urdu ASR runtime in a Windows debug build

The three ONNX models can reuse an approved Python executable. Approve the
interpreter in Library, then set `BOLAI_DEV_ASR_PYTHON` to its absolute path
before launching the debug build. Optionally set `BOLAI_DEV_ASR_MODELS` to the
parent folder of the four model folders. BOL AI copies only files that match
the catalogue hashes and downloads the rest. It uses its managed runtime if
the approved Python fails the model check. ESPnet uses a separate managed
runtime because its PyTorch and Python requirements differ.

Windows x64 release builds provision their runtimes from the Models page.

## Linux installation

Build a bundle using the command above and choose the package for your distribution. For a Debian package, install the generated file with `sudo apt install ./your-package.deb`. The bundle includes the application resources and native libraries.

## Troubleshooting

### Linux shortcuts and pasting

On Wayland, configure a compositor shortcut to run `bolai --toggle-transcription` if the desktop does not pass global shortcuts to the app. For paste support, install `wtype` on compositors that support the virtual keyboard protocol, or configure `ydotool` on systems that use it. On X11, BOL AI can use `xdotool`. Select the matching tool under **Advanced**.

### macOS shortcuts and Secure Input

macOS limits global keyboard listeners while an app holds Secure Input. Finish editing the password or leave the secure field, then retry the shortcut. If the warning persists, close the app shown in the warning and check **System Settings → Privacy & Security → Accessibility** for BOL AI.

### macOS Accessibility remains enabled after a local rebuild

Local builds use the ad-hoc `signingIdentity: "-"`. A rebuild can have a new macOS code
identity while the old **System Settings > Privacy & Security > Accessibility** entry
remains visibly enabled, leaving BOL AI on `Waiting...`.

After installing the final bundle at `/Applications/BOL AI.app`, quit BOL AI, clear only its
stale Accessibility record, then reopen it:

```bash
osascript -e 'tell application id "com.bolai.desktop" to quit' || true
tccutil reset Accessibility com.bolai.desktop
open "/Applications/BOL AI.app"
```

Grant Accessibility again when prompted. This does not reset Microphone or other TCC
services, and official releases normally do not need it.

For optional diagnosis, compare the designated requirements of the previous and rebuilt
bundles:

```bash
codesign -dr - "/path/to/previous/BOL AI.app" 2>&1
codesign -dr - "/Applications/BOL AI.app" 2>&1
```

An ad-hoc requirement contains a `cdhash`; a changed requirement confirms the rebuild is
not covered by the old grant. The reset procedure does not require this check.

See [issue #1618](https://github.com/cjpais/Handy/issues/1618) for the related onboarding
and stale-permission report.

### AppImage build fails on Arch / rolling-release distros

`linuxdeploy` bundles its own `strip` binary which is too old to process system libraries built with newer toolchains on rolling-release distros (Arch, CachyOS, Manjaro, EndeavourOS).

The error from Tauri:

```
Bundling <generated BOL AI AppImage>
failed to bundle project `failed to run linuxdeploy`
```

Tauri swallows the real linuxdeploy error. To see it, run linuxdeploy manually:

```bash
cd src-tauri/target/release/bundle/appimage
~/.cache/tauri/linuxdeploy-x86_64.AppImage --appimage-extract-and-run \
  --appdir ./your-app.AppDir --plugin gtk --output appimage
```

**Workaround:** The binary, deb, and rpm bundles all build fine — only the AppImage step fails. To skip it:

```bash
bun run tauri build --bundles deb
```

Then install the generated `.deb` as described in [Linux installation](#linux-installation).

### Windows build fails with path-limit errors (`MSB3491` / `FTK1011` / `MSB6003`)

On Windows the native build can fail partway through `transcribe-cpp-sys` with
any of these (all the same root cause):

```
error MSB3491: Could not write lines to file "...VCTargetsPath.tlog\VCTargetsPath.lastbuildstate".
Path: ... exceeds the OS max path limit. The fully qualified file name must be less than 260 characters.
```

```
FileTracker : error FTK1011: could not create the new file tracking log file:
...\vulkan-shaders-gen-build\...\cmTC_xxxxx.tlog\link.write.1.tlog.
The system cannot find the path specified.
```

```
error MSB6003: The specified task executable "CL.exe" could not be run.
System.IO.DirectoryNotFoundException: Could not find a part of the path ...
```

This is **not** a code or toolchain problem — it's Windows' legacy 260-character
path limit (`MAX_PATH`), overflowed by the Vulkan shader generator's nested
CMake build tree on top of Cargo's already-deep
`target\release\build\<crate>-<hash>\out\build\...` directory.

Since `transcribe-cpp` 0.1.3 this is mitigated automatically: the native build
compiles through a short NTFS junction under `%LOCALAPPDATA%\tcs` (created
without admin rights), so a normal checkout builds with no setup. Enabling
Windows long paths does **not** reliably help here — MSBuild's native
`FileTracker` (`tracker.exe`) ignores the long-paths flag — which is why the
junction, not the registry flag, is the fix.

If you still see the errors above, junction creation was likely blocked
(filesystem or corporate policy) — the failing build's log then contains a
`transcribe-cpp-sys: could not create short build junction ...` warning — or
your checkout is deep enough to overflow even the shortened layout. Work
around either case with a short Cargo target directory:

```powershell
# Per-shell:
$env:CARGO_TARGET_DIR = "C:\h"

# Or persist it for all future terminals (note: redirects ALL your
# Rust projects' build output, not just BOL AI):
[Environment]::SetEnvironmentVariable('CARGO_TARGET_DIR', 'C:\h', 'User')
```

Artifacts then land in `C:\h\release\...` instead of the repo's
`src-tauri\target\`. Open a **new terminal** if you persisted the variable —
it is only picked up by freshly started processes. Then `bun run tauri dev`
and `bun run tauri build` work normally.

### Windows `tauri build` fails at bundling with `program not found`

If the build compiles all the way to `Built application at: ...\bolai.exe` and
then fails with:

```
Signing C:\...\bolai.exe with a custom signing command
failed to bundle project `program not found`
```

Check whether your build configuration supplies a custom `signCommand`.
If it names a tool available only in your release environment, build locally
without signing or skip bundling:

```powershell
# Build a local Windows installer without signing:
bun run tauri build --bundles nsis --no-sign

# Or compile a release binary without the installer/signing step:
bun run tauri build --no-bundle
```
For a private Windows build that includes the project's `JameelNooriNastaleeq.ttf`, run
`bun run tauri build --config src-tauri/tauri.local-font.conf.json` from the
repository root. Development mode also uses the supplied font. Distributable
builds use an installed copy or the system Urdu fallback. To make a user-supplied
copy available to a standard build, place `JameelNooriNastaleeq.ttf` in the BOL AI
application data folder and restart. On Windows that folder is
`%APPDATA%\com.bolai.desktop` for a standard install and `Data` for a portable one.

## Comparing VAD on a recording

Use the same original 16 kHz mono PCM WAV for both runs. The VAD override
applies only to the headless process. ON replays the configured microphone VAD
before batch decoding. OFF sends the original samples and keeps fixed windows
for models that need chunking. Both commands write the resulting text to stdout.
Use Debug or Trace logging for sample counts, VAD settings and chunk timings.

```powershell
bolai --transcribe-file sample.wav --model handy-computer/medasr-gguf/medasr-Q8_0.gguf --medasr-mode standard --vad on --json
bolai --transcribe-file sample.wav --model handy-computer/medasr-gguf/medasr-Q8_0.gguf --medasr-mode standard --vad off --json
```
