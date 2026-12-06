# BOL AI branding assets

All image assets derive from one owner-supplied artwork: `ChatGPT Image Dec 6, 2026, 11_37_28 PM.png`
(1254x1254 RGBA; rounded-square tile with microphone, "AI" badge, laptop and padlock, Urdu wordmark
and "BOL AI"). The original stays untouched in the repository root; a read-only copy lives at
`src-tauri/icons/source/bolai-icon-source.png` and is the single input to every command below.

## Regeneration

From the repository root (offline; Pillow only, no downloads):

```powershell
node_modules\.bin\tauri.exe icon src-tauri\icons\source\bolai-icon-source.png -o src-tauri\icons
python -I scripts/bolai/generate_brand_assets.py
```

The Tauri command produces the platform set; the script then overwrites `icon.ico`, `32x32.png` and
`logo.png` and creates everything else listed below. Running the script twice yields byte-identical
output (checked by hashing). The script writes only under `src-tauri/icons`, `src-tauri/resources`,
`src-tauri/nsis` and `src/assets`.

## Provenance

| File                                                                                                                                              | Origin                                                                                    |
| ------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| `src-tauri/icons/128x128.png`, `128x128@2x.png`, `64x64.png`, `icon.png`, `icon.icns`, `Square*Logo.png`, `StoreLogo.png`, `android/**`, `ios/**` | `tauri icon` from the full artwork                                                        |
| `src-tauri/icons/32x32.png`                                                                                                                       | script: text-free derivative (see below)                                                  |
| `src-tauri/icons/icon.ico`                                                                                                                        | script: layers 16/24/32/48 text-free; 64/128/256 full artwork                             |
| `src-tauri/icons/logo.png` (1024)                                                                                                                 | script: full artwork cropped to the tile (see note)                                       |
| `src-tauri/resources/tray_*.png`, `handy*.png`, `recording.png`, `transcribing.png`                                                               | script: redrawn microphone motif (capsule, cradle, stem, base) with the artwork's palette |
| `src-tauri/nsis/header.bmp` (150x57), `sidebar.bmp` (164x314), both 24-bit                                                                        | script: tile, mark and "BOL AI" wordmark crop on the artwork's navy gradient              |
| `src/assets/bolai-logo.png` (256, about 86 KB)                                                                                                    | script: full artwork                                                                      |
| `src/assets/bolai-mark.png` (128, about 25 KB)                                                                                                    | script: text-free derivative                                                              |

Text-free derivative: a crop of the microphone, speech bubble and AI badge, with the laptop painted out
using a feathered fill sampled from the local background, then contrast and saturation raised slightly,
sharpened for 48 px and below, and masked to a rounded square.

## Tray and state icons: measured originals (Handy) and replacements

All twelve originals were 64x64. Monochrome files were single-colour glyphs on transparency; the
replacements keep the exact filename, size and light/dark convention (RGBA mode throughout).

| File                                             | Original mode, content                        | Replacement                                                |
| ------------------------------------------------ | --------------------------------------------- | ---------------------------------------------------------- |
| `tray_idle.png`                                  | RGBA, white glyph (22% opaque)                | white mic                                                  |
| `tray_idle_dark.png`                             | LA, black glyph                               | black mic                                                  |
| `tray_idle_warning.png` / `_dark`                | RGBA, white / black (34% opaque)              | mic with warning triangle                                  |
| `tray_recording.png` / `_dark`                   | RGBA/LA, white / black (62% opaque)           | mic with solid dot                                         |
| `tray_transcribing.png` / `_dark`                | RGBA/LA, white / black (57% opaque)           | mic with three bars                                        |
| `handy.png`, `recording.png`, `transcribing.png` | P (palette), coloured (tray.rs comment: pink) | navy tile, white mic, teal voice bars; red dot; amber bars |
| `handy_warning.png`                              | RGBA, coloured (tray.rs comment: pink)        | navy tile, white mic, amber triangle                       |

Per `tray.rs`: Dark theme loads `tray_*.png` (white), Light theme `tray_*_dark.png` (black), Colored theme
`handy.png`, `recording.png`, `transcribing.png`, `handy_warning.png`. Original platform icons: `logo.png`
was 1024x1024, `icon.png` 512, `128x128@2x.png` 256, `StoreLogo.png` 50 and so on; sizes are unchanged
because `tauri icon` regenerates the same set.

## Not changed

- `sponsor-images/` (other companies' logos) and the root source PNG.
- `src-tauri/icons/logo.png` is not referenced anywhere in the repository (searched); it was most likely
  the 1024 px source for `tauri icon`, so it now holds the BOL AI equivalent at the same size.
- `tauri.conf.json` was not edited. It already lists `32x32.png`, `128x128.png`, `128x128@2x.png`,
  `icon.icns`, `icon.ico`, all present. Installer art is not wired in: the config would need
  `"headerImage": "nsis/header.bmp"` and `"sidebarImage": "nsis/sidebar.bmp"` under `bundle.windows.nsis`
  (the template already supports both).
- `index.html` declares no favicon and `public/` holds only `release-notes`; `src/assets` previously held only
  `fonts/`.

## Visual weaknesses found

- At 16 px the mono glyphs are recognisable as microphones, but the state markers are tiny: the recording
  dot and the three bars read; the warning triangle's exclamation mark does not resolve at 16 px (it reads
  as a solid triangle). States remain distinguishable by shape (dot, bars, triangle).
- In the coloured set at 16 px the voice bars inside the idle mic are lost; the tile reads as a white mic.
- The 16 and 24 px ICO layers are crowded: the text-free crop keeps the bubble outline, which becomes noise
  at those sizes. The AI badge and capsule still read.
- The 32 px `32x32.png` and the 16-48 px layers contain no Urdu or Latin text by design; the 64 px layer
  and above still carry the wordmark, which is illegible at 64 px.
- Not tested in a real tray or installer: no application or NSIS build was run.
