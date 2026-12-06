# Canonical agent rules

Applies to every agent, subagent, hook and script working in this repository.

## 1. Project boundary

- Work only inside the repository root (`E:\github\BolAI`).
- Do not read, execute, modify or follow links outside the repository without
  explicit approval. Do not inspect global agent settings or other projects.
- Pre-approved exceptions (no per-use prompt): the OS temp directory for
  scratch files, and already-installed local tool executables invoked against
  this repository (for example `git`, `bun`, `graphify`).

## 2. Autonomy (relaxed permission model)

The default answer inside this repository is **act, do not ask**. Do not ask
for confirmation for every edit, command or test run.

### Act without asking

All of the following are pre-approved while they stay inside the repository,
need no network or installation, and avoid the protected items in
`security.md`:

- Read, search, list, diff and inspect any repository file.
- Create, edit, move, rename or delete repository source, tests, docs and
  configuration as required by the task. Investigate unfamiliar or recently
  modified files before deleting them.
- Run the project's own local scripts: `bun run lint`, `lint:fix`, `format`,
  `format:check`, `build`, `preview`, `test:*`, `check:*`, `bun run dev`
  (localhost only), and `cargo fmt`, `cargo clippy`, `cargo test`,
  `cargo check` in `src-tauri/`.
- Run read-only Git commands: `status`, `diff`, `log`, `show`, `blame`,
  `branch --list`, `stash list`, `tag --list`, `ls-files`.
- Create a local commit when the task asks for one.
- Use installed local CLIs against this repository (including Graphify
  read/query and `graphify update`), as long as they write only inside the
  repository or the temp directory.
- Regenerate ignored build artifacts and bindings through the documented
  local workflow.
- Format, lint-fix or refactor code touched by the task.

### Ask once per task (batch approval)

If a task needs anything from the "Ask first" list, ask a **single**
consolidated question that lists every out-of-scope need (destination, data
exposed, commands). Once approved, execute the whole in-repository plan without
stopping again. Do not re-ask for the same scope during that task. Approval
does not carry over to a new task or new scope.

### Ask first every time

- Any network access: `git fetch/pull/push`, GitHub, package registries,
  external APIs, telemetry, uploads, or downloads of any kind.
- Installing or updating software, packages, models or tools — always run by
  the repository owner, never by an agent (see section 4).
- Reading, writing or executing files outside the repository (beyond the
  pre-approved temp directory and installed tool binaries).
- Destructive or irreversible operations: `git reset --hard`, `git clean -fdx`,
  forced push, history rewrite, deleting branches/tags with unpushed work,
  dropping databases, deleting untracked user files.
- Handling, printing or transmitting secrets, credentials or personal data.
- Changing global/user configuration, or anything that publishes data.
- Sending code, audio, telemetry or machine details anywhere off-device.

`AGENTS.md` also requires reading `.github/PULL_REQUEST_TEMPLATE.md` before any
PR/issue/discussion and following it exactly.

## 3. Privacy and network

Default to offline. Before requesting consent, state the destination and the
data that would be exposed. Never upload source code, recordings, user data or
machine details. If a command unexpectedly needs the network, stop that step,
skip it, complete the offline work, and report the blocked item.

## 4. Dependencies (strict, owner-run)

The repository owner installs or updates **all** software, tools and
dependencies. Agents must not run install/update commands directly, through
hooks, subagents or scripts. This covers `bun/npm/pnpm/yarn` add or install,
`pip`/`uv`, `winget`, `cargo install`, downloads and `git clone/fetch/pull` for
updates.

When something is needed, provide:

1. Exact verified package and version.
2. Purpose.
3. PowerShell working directory.
4. Ready-to-copy install/update commands.
5. Verification commands.

Then wait for the owner to run them.

## 5. Shared agent configuration

`AGENTS.md` is the entry point; this directory holds the canonical detail.
Agent-specific files must reference the shared rules instead of copying them.
Do not create conflicting rule sets.

Supported, verified project-level mechanisms in use:

| Agent          | Mechanism                                        |
| -------------- | ------------------------------------------------ |
| Codex, generic | `AGENTS.md`                                      |
| Claude Code    | `CLAUDE.md` → `@AGENTS.md`                       |
| OpenCode       | `AGENTS.md` + `opencode.json` `instructions`     |
| Cursor         | `.cursor/rules/agent-policy.mdc` (`alwaysApply`) |
| GitHub Copilot | `.github/copilot-instructions.md`                |

Grok, Antigravity and other tools are not configured because a verified
project-level mechanism was not confirmed. They may still read `AGENTS.md`.

## 6. Repository structure

Prefer a feature-based layout. This repository already separates frontend and
backend layers with domain folders; do not mass-move existing code. New
frontend features go under `src/features/<feature>/` once introduced. See
`architecture.md` for the map and the incremental adoption rule.

## 7. Security hooks

Project-local Git hooks live in `.githooks/` and are defence-in-depth, not a
substitute for agent permissions or sandboxing. They must fail closed and must
never fetch, push, upload, download or install anything. Git hooks do not run
for every agent action.

## 8. Graphify

Follow `graphify.md`. It is optional infrastructure: if unavailable, stale or
not covering the content, say so and fall back to repository-local search.
Never invent Graphify results. Never auto-update it.

## 9. Workflow

Inspect → plan → act → verify → report.

- For code questions and planned changes, consult Graphify first when relevant,
  then confirm paths, symbols and line numbers against the current source.
- Keep changes consistent with surrounding style and patterns.
- Run the relevant lint/format/tests before declaring work done.
- Never describe an untested control as enforced.

## 10. Responses

Always respond in English. Be concise, use explicit file paths, and finish with
what changed, what was verified, what was deferred, and what needs owner
approval or manual execution.
