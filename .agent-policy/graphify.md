# Graphify policy

Graphify turns the repository into a persistent knowledge graph. It is shared
by all agents through one verified local installation; do not install a copy
per agent.

## Verified local facts (offline, 2026-12-06)

- CLI: `C:\Users\Rising\.local\bin\graphify.exe`
- Version: `graphify 0.9.115`
- Local map built 2026-12-07: 5142 nodes, 12532 edges, 225 communities
  (`graphify update .`, offline AST only; 38 unclassified files skipped)
- Graph output default: `graphify-out/graph.json` (git-ignored, never commit)
- Help verified locally, including: `install [--platform P]`, `hook install`,
  `hook status`, `update`, `query`, `path`, `explain`, `section`, `affected`,
  `god-nodes`.

## Session rule

Before Git commands or significant code changes:

1. Read `AGENTS.md` and this file.
2. Check availability offline: `graphify --version`.
3. Check for an existing map: `graphify-out/graph.json` and its freshness.
4. If absent, stale or not covering the content (documents, SQL, generated
   files), say so and use repository-local search instead.

Never invent Graphify output. Always confirm important paths, symbols and line
numbers against the current source with `grep` or direct file inspection.

## Use

- Code questions, architecture/dependency analysis, planned changes:
  `graphify query "<question>"`, `graphify explain "<node>"`,
  `graphify path "A" "B"`, `graphify affected "X"`, `graphify god-nodes`.
- Refresh after code changes without an LLM:
  `graphify update .` (AST only, no network).
- `graphify extract`, `cluster-only`, `label` may call an external LLM backend
  and therefore require explicit network approval. Default to `update`.

Operations are allowed when they read/write only inside this repository or the
temp directory. If a command would write outside the repository, stop and ask.

## Manual installation and agent integration (owner-run)

`graphify install` writes to platform configuration directories, which may be
outside this repository. The owner runs it; the agent only provides commands.

```powershell
# from E:\github\BolAI
graphify install --platform opencode
graphify install --platform cursor
graphify install --platform claude
graphify install --platform codex
```

Add platforms only after checking that the target path is intended. Record the
actual platform support and version in `verification.md` after running.

## Git hooks (deferred, owner-run)

`graphify hook install` installs post-commit/post-checkout/post-merge/
post-rewrite hooks (verified from `graphify --help`). It is **not** run by this
setup because it modifies Git configuration and its exact target must be
confirmed first.

Before running it:

```powershell
git config --get core.hooksPath   # currently .githooks (project hooks)
graphify hook status
```

This repository already uses `core.hooksPath = .githooks` for `pre-commit` and
`pre-push`. If Graphify installs into `.git/hooks` or changes `core.hooksPath`,
only one directory can be active; chain the two sets in one directory rather
than overwriting either. After the owner confirms, run a disposable local test
and record the result. Hooks must never fetch, pull, push, upload, download or
install anything.

## Generated output and updates

- Keep `graphify-out/` and rebuild logs inside the repository and git-ignored.
- Auto-refresh is acceptable via `graphify update .` after code changes.
- Check local status every session. Never contact GitHub or update Graphify
  automatically. After approval for an online check/update, give exact
  PowerShell commands and wait for the owner, then validate locally.
