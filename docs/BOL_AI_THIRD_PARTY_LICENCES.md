# Third-party licences

This is a starting register, not a complete licence audit. Run `cargo about`/`license-checker` (owner-approved) before release.

| Component | Licence | Notes |
|---|---|---|
| Handy (upstream, CJ Pais) | MIT | BOL AI is derived from it. `LICENSE` and copyright are retained. |
| transcribe.cpp / ggml | MIT (verify) | Local speech recognition. |
| Tauri, React, Zustand, Tailwind | MIT / Apache-2.0 | Application framework and UI. |
| `@handy-computer/models` | See package | Model catalogue used by the UI. |
| Silero VAD | MIT | Voice activity detection. |

## Models in the owner's library
Licences per model are listed in `BOL_AI_MODEL_INVENTORY.md`. Models marked non-commercial (for example the `woof` TTS model and the CC BY-NC ASR model) must not be bundled or redistributed with BOL AI. BOL AI only references them in place.

## Branding
The BOL AI logo was supplied by the repository owner. Sponsor images in `sponsor-images/` belong to their owners and are untouched.
