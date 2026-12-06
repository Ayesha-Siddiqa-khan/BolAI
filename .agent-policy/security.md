# Security model

Defence-in-depth for a local-first, offline-by-default repository. These
controls are advisory or Git-boundary checks; they do not sandbox the agent.

## Protected items

Do not edit, delete or rewrite without an explicit request:

- `.git/` internals (object store, refs, config beyond `core.hooksPath`).
- `.github/workflows/` — CI can publish or sign artifacts.
- `.agent-policy/` — may be improved as part of a task, but never silently
  weakened; report any change to the autonomy or security sections.
- `.githooks/` — do not disable or bypass during normal work.
- Lockfiles (`bun.lock`, `Cargo.lock`) — only changed by the owner's package
  manager run, never hand-edited.
- `src-tauri/resources/models/` — large binary models, not committed.
- Signing material, certificates, entitlements, updater keys.
- Any file matching a secret pattern (`.env*`, `*.pem`, `*.key`, `id_rsa*`,
  `credentials.*`, `secrets.*`).

## Secrets

- Never print, log, commit or transmit secrets. Never commit real `.env`
  files; `.env.example` / `.env.template` are allowed.
- If a secret appears in the working tree, do not copy it. Report the file
  path only.
- Redact keys, tokens, auth headers, prompts and file contents from any
  diagnostics you share.

## Local Git hooks (`.githooks/`)

Enabled with `git config core.hooksPath .githooks` (repository-local only,
no network, no software installed).

### `pre-commit` (staged content)

Fails closed when:

- a secret-like filename is staged;
- a path under `graphify-out/` is staged;
- a symlink in the index points outside the repository;
- added lines match known secret patterns (AWS, GitHub, Slack, OpenAI-style
  keys, private-key blocks);
- a staged blob is larger than 5 MB.

### `pre-push` (outgoing commits)

Reads the refs Git passes on stdin and scans the commits actually being pushed
(`remote_sha..local_sha`, or the new branch's commits not present in local
remote-tracking refs). It never fetches. Fails closed on secret-like filenames,
`graphify-out/` output, or secret patterns in added lines.

Bypassing with `--no-verify` is an owner decision only.

## Known gaps (state honestly)

- Hooks only run on `git commit` / `git push`; they do not police every agent
  action, edit or shell command.
- Path-escape checks cover Git-tracked symlinks, not arbitrary shell writes.
- There is no network egress control; offline behaviour depends on the agent
  rules in `rules.md`.
- Hook tests are documented in `verification.md`. Do not claim a control is
  enforced beyond what is tested there.

## Windows notes

Hooks are POSIX `sh` scripts run by Git for Windows. Keep them `LF`-terminated
(`.gitattributes` enforces `eol=lf`). On macOS/Linux the executable bit must be
present (`git update-index --chmod=+x .githooks/pre-commit .githooks/pre-push`).
