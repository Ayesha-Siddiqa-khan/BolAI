# Agent policy (canonical)

This directory is the single source of truth for how AI coding agents work in
this repository. Agent-specific files (`AGENTS.md`, `CLAUDE.md`,
`.cursor/rules/`, `opencode.json`, Copilot instructions) only point here or
add tool-specific mechanics; they do not restate these rules.

## Read order

1. `../AGENTS.md` — repository commands, architecture and Handy-specific rules.
2. `rules.md` — canonical behaviour and the autonomy model.
3. `security.md` — protected paths, secrets, hooks and known gaps.
4. `architecture.md` — repository map and where new code goes.
5. `skills.md` — shared agent skills policy.
6. `graphify.md` — Graphify session rule, verified local facts and commands.
7. `verification.md` — what was actually verified, deferred or still needs approval.

If two documents disagree about safety, the stricter one wins. The autonomy
grants in `rules.md` are deliberate and override the "ask before every action"
wording of older setup documents.

## Autonomy in one paragraph

Inside this repository, act without asking: read, search, edit source and
docs, run the project's lint/format/test/build scripts, and use already
installed local CLI tools. Ask **once per task, up front**, for anything that
leaves the repository, uses the network, installs or updates software, or is
destructive and irreversible. Dependency installation is always performed by
the repository owner, never by an agent. See `rules.md` for the exact lists.

## Change control

- Agents may improve these files as part of a task, but must not silently
  weaken a rule. Any change to `security.md` or the autonomy lists must be
  called out in the final report.
- Generated output (`graphify-out/`) is git-ignored and must never be committed.

Owner-approved relaxation: 2026-12-06. The repository owner asked that
in-repository work proceed without repeated permission prompts; all other
rules from the project setup specification remain in force.
