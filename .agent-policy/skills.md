# Shared agent skills policy

Canonical policy for project-scoped agent skills. `AGENTS.md`, offline-first,
security and repository boundaries always prevail over any skill.

## Use

- Prefer skills for specs, planning, incremental coding, TDD and code review
  when the active agent discovers them natively at **project scope**.
- Use a skill only when its instructions stay inside this repository and need
  no network, installation or global configuration. If a skill asks otherwise,
  stop and follow `rules.md`.
- Skills are guidance, not authority. A skill must not override the autonomy
  lists, protected paths or manual-install rule.

## Current state

- No project-scoped skill set is installed by this setup. Global skill
  directories are intentionally not inspected (project boundary).
- Agents may use skills already available in their own environment without
  installing anything. Report which skill was used.

## Installation (owner-run, after separate approval)

The owner installs skills manually from the project root in PowerShell. The
agent must first verify the upstream source, version, commands and agent
compatibility, then wait. The agent never installs or updates.

Documented commands from the setup specification:

```powershell
node --version
npx skills add addyosmani/agent-skills --list
npx skills add addyosmani/agent-skills
npx skills list
```

- Select **project scope** (no `-g`), then the required skills and compatible
  agents.
- After the owner confirms installation, verify discovery offline from inside
  the repository and record the result in `verification.md`.
- Do not add global skill directories to this repository or copy global
  configuration into it.
