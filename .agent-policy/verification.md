# Verification record

Last updated: 2026-12-07. Only items actually tested are marked verified; do
not treat the rest as enforced.

## Verified

| Item                      | Result                                                                                                                                      |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Setup specification read  | `Universal_AI_Agent_Project_Setup_With_Shared_Agent_Skills final.docx` (39 paragraphs, rules 1–7 plus Graphify and deliverables)            |
| Repository inspected      | Git worktree on branch `bolai-development`; remote `upstream` = `cjpais/Handy.git`; existing `AGENTS.md`, `CLAUDE.md`, README, CI workflows |
| Shared policy created     | `.agent-policy/` with README, rules, security, architecture, skills, graphify, verification                                                 |
| Agent entry points        | `AGENTS.md` section + `CLAUDE.md`, `opencode.json` `instructions`, `.cursor/rules/agent-policy.mdc`, `.github/copilot-instructions.md`      |
| Git version               | `git 2.52.0.windows.1`                                                                                                                      |
| Graphify availability     | `graphify 0.9.115` at `C:\Users\Rising\.local\bin\graphify.exe` (`graphify --version`, offline)                                             |
| Graphify CLI surface      | `--help` verified: `install [--platform P]`, `hook install/status`, `update`, `query`, `path`, `explain`, `affected`, `god-nodes`           |
| Graphify map built        | `graphify update .` (offline AST): 5142 nodes, 12532 edges, 225 communities; outputs in git-ignored `graphify-out/` (2026-12-07)            |
| Hooks enabled             | `git config core.hooksPath` → `.githooks` (repository-local)                                                                                |
| `pre-commit` test         | normal commit passthrough; blocked AWS-token line, `.env`, `graphify-out/`, >5 MB blob; allowed `.env.example`                              |
| `pre-commit` symlink test | blocked symlink pointing outside the repo; allowed internal symlink                                                                         |
| `pre-push` test           | normal push to a local bare remote passed; push of a commit containing a GitHub token blocked                                               |
| Hooks offline             | tested against a local temp repository and local bare remote; no network used                                                               |

Test method: disposable Git repositories under the OS temp directory with a
copy of `.githooks/`; temporary directories removed afterwards. No commit,
push or hook change was made against this repository's real history.

## Deferred / requires owner action

| Item                          | Why                                                                     | Command (owner runs)                                                                                                           |
| ----------------------------- | ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| Shared skill installation     | Downloads from the network; agent must not install                      | `node --version`; `npx skills add addyosmani/agent-skills --list`; `npx skills add addyosmani/agent-skills`; `npx skills list` |
| Graphify platform integration | Writes to platform config dirs, possibly outside this repo              | `graphify install --platform opencode` (and/or `cursor`, `claude`, `codex`)                                                    |
| Graphify Git hooks            | Modifies Git config; confirm target and avoid clashing with `.githooks` | `graphify hook status`, then `graphify hook install`                                                                           |
| Network/update checks         | Requires explicit approval                                              | Provide commands per `graphify.md`                                                                                             |
| Antigravity / Grok configs    | No verified project-level mechanism confirmed                           | None; they can read `AGENTS.md`                                                                                                |

## Not configured (unverified or needs approval)

| Item                       | Status                                                                                                                                                                                                                  |
| -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Context7                   | Not configured. It is a documentation service and needs a network/MCP decision; no request was made. Use only after explicit approval.                                                                                  |
| Ponytail                   | Not configured. Source, compatibility and permissions were not verified, and no installation was attempted.                                                                                                             |
| Graphify upstream identity | The installed CLI reports `graphify 0.9.115`, but the upstream GitHub project was not confirmed online (network requires approval). Owner should confirm the installed tool is the intended project before integration. |
| Antigravity / Grok         | No verified project-level mechanism confirmed; left to `AGENTS.md`.                                                                                                                                                     |

## Notes and limitations

- The earlier `graphify_git_hooks_setup_status.txt` in the repo root is
  outdated (it reported "not a Git working tree"). This file supersedes it;
  the old file was left untouched.
- Hooks only run on Git operations, not on every agent action.
- On macOS/Linux, mark hooks executable before committing:
  `git update-index --chmod=+x .githooks/pre-commit .githooks/pre-push`.
- `graphify update` is AST-only and offline; `extract`, `cluster-only` and
  `label` may call an external LLM backend and need network approval.
- `pre-push` validates outgoing commits for secrets and generated output, but
  not Graphify map freshness; freshness hooks belong to the deferred
  `graphify hook install` step.
- The local graph exceeds 5000 nodes, so `graphify-out/graph.html` uses the
  aggregated community view (225 communities). Use `graphify query`/`explain`
  for node-level detail, or rebuild with `--obsidian`.
