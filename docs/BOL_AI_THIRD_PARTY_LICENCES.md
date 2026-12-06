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
The BOL AI logo was supplied by the repository owner. Handy's sponsor images were removed from the repository.

## Upstream branding notice
Handy's licence notice states that the Handy name, logo, icon and brand assets are not open source and that forks must use their own branding and must not imply endorsement or affiliation. BOL AI therefore ships none of Handy's brand assets, removes Handy's sponsor and integration promotion, and states that it is independent. Remaining mentions of "Handy" are limited to attribution of the MIT-licensed code, internal identifiers (for example `HANDY_*` environment variables, `handy-*.wav` names, `handy_keys`) and links to upstream documentation. Renaming the internal identifiers is a follow-up.

## Upstream licence check (fetched 2026-12-07 from github.com/cjpais/Handy)
- `LICENSE`: standard MIT, "Copyright (c) 2025 CJ Pais". BOL AI keeps this file unchanged. Requirement: keep the copyright and permission notice in all copies or substantial portions.
- README: "MIT License"; the Handy name, logo, icon and brand assets are not open source; forks must use their own branding and not imply endorsement or affiliation.
- `CONTRIBUTING.md`: contributions are MIT. No trademark, brand, NOTICE or THIRD_PARTY file found at top level.
- Not stated upstream (unknown): licences of the downloadable Whisper, Parakeet and Silero models, the sponsor images, and the third-party Raycast extension. Subfolders and `handy.computer` terms were not read.

### Open items to avoid future licence trouble
1. Keep `LICENSE` and the "Based on Handy" attribution; never remove either.
2. Do not use the Handy name or logo as BOL AI's brand, and do not suggest endorsement.
3. `sponsor-images/` (third-party logos of Handy's sponsors) has been deleted from the working tree at the owner's instruction; the deletion is not committed.
4. Model downloads use Handy's hosting (`blob.handy.computer`, `handy-computer/*`). The terms for using that hosting from a fork are unknown; ask upstream or host your own copies before public release.
5. Check the licence of each model before bundling anything (see the inventory); do not bundle non-commercial models.
6. Run a dependency licence report (owner-approved) before release.
