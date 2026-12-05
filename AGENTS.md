# AGENTS.md

Instructions for every AI coding agent (Claude Code, Codex, Copilot, Cursor, Gemini, ...) and its subagents working in this repository. `CLAUDE.md` only imports this file, so Claude Code reads the same rules.

## Project

Find My X is an individual bachelor project (UHasselt) by Michael Neys: an indoor-navigation web platform with a library as the demo. See the [README](README.md) for the overview and [`docs/`](docs/) for the design.

- **Rust workspace** in [`crates/`](crates/): `fmx-core` (domain types), `fmx-routing` (A\*, no I/O), `fmx-server` (Axum, `sqlx`, SQLite) and `fmx-wasm` (router for the PWA).
- **Frontend** in [`frontend/`](frontend/): SvelteKit, Svelte 5, TypeScript, Tailwind CSS, Paraglide for UI text.
- The current phase is in the [roadmap](docs/roadmap.md). Do not build things from later phases unless asked.

## Conventions

All work in this repository MUST follow the project conventions in [`docs/conventions.md`](docs/conventions.md). Read that file before you start. It covers naming, function contracts, formatting, error handling, logging, tests, the frontend, Git (branches, Conventional Commits, pull requests) and Markdown documentation.

- The backend is **Rust**, the frontend **TypeScript + Svelte**. Do not add other languages.
- Use the names from the [glossary](docs/glossary.md) and the [data model](docs/data-model.md). Code uses generic names (`item`, `rack`, `level`); "book" only appears in UI messages.
- `fmx-core` and `fmx-routing` MUST stay free of database, network, file-system and async code (they compile to WebAssembly).
- A material design change gets an [ADR](docs/adr/), and the affected documents in `docs/` are updated with it.

When this file and `docs/conventions.md` disagree, `docs/conventions.md` wins.

## Rules for every change

- **Never delete, skip or weaken a test to make it pass.** If a test seems wrong, stop and ask.
- **Do not add a dependency** (a `Cargo.toml` or `package.json`) without asking first.
- **The code follows the design docs.** If the code must deviate, do not change it quietly: say so, and change the docs as described below.
- **Done means** the checks under [Running commands](#running-commands) that cover the changed files pass. Report the checks you actually ran.

## Roles: tests, code and docs

A new behaviour (a router rule, a validation rule, an API endpoint) is built test first, by separate roles. **Agents draft and propose; Michael Neys approves the tests and every design change.**

1. **Specify** (person): pick the roadmap item and the rule it implements in the design docs (for example [`routing.md`](docs/routing.md), [`data-model.md`](docs/data-model.md)).
2. **Write the tests** (`test-writer`): behaviour tests from that rule, one per outcome and edge case, plus the signatures they need with `todo!()` bodies. The tests must fail for the right reason.
3. **Approve and commit the tests** (person): read the assertions, then commit them on their own (`test(<scope>): ...`).
4. **Implement** (`implementer`): make the tests pass without changing them. From then on, `git diff` against the test commit must show no change to the tests.
5. **Change the docs** (`docs-writer`): the only role that edits `docs/`. It applies small fixes that keep the design the same, and turns real design changes (new concept, changed rule, new ADR) into a proposal. A person approves the proposal before it is applied.
6. **Review** (`/pre-pr`, then the author reads the pull request).

Frontend UI code, configuration and small fixes may skip steps 2 and 3; the rules above still apply.

Claude Code has this set up in [`.claude/`](.claude/). Other tools do not load it, so follow the same roles and rules by hand, with a separate session per role:

| What                                                             | Does                                                                                          |
| ---------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| [`test-writer`](.claude/agents/test-writer.md)                   | Writes the failing behaviour tests and the signatures they need; never the implementation     |
| [`implementer`](.claude/agents/implementer.md)                   | Makes approved tests pass; never changes tests or docs, reports design change requests        |
| [`docs-writer`](.claude/agents/docs-writer.md)                   | Only editor of `docs/`; applies small fixes, proposes design changes for a person to approve  |
| [`conventions-reviewer`](.claude/agents/conventions-reviewer.md) | Read-only agent: checks a diff against `docs/conventions.md`                                  |
| [`design-reviewer`](.claude/agents/design-reviewer.md)           | Read-only agent: checks a diff against the design and planning docs, lists docs to update     |
| [`/pre-pr`](.claude/skills/pre-pr/SKILL.md)                      | Runs the Rust and frontend checks, both reviewers in parallel, and checks the AI log          |
| Hooks in [`settings.json`](.claude/settings.json)                | At session start: reminds about the AI log. At the end of a turn: blocks once when files changed but `docs/ai-usage.md` did not |

The main session coordinates: it starts the agents one after another, passes the request and the approvals of the person between them, and is the only one that commits. Agents cannot start each other. The reviewers stay read-only and separate from the writers, so that the one who checks is never the one who wrote.

## Reviews before a pull request

Before a pull request, check the branch against [`docs/conventions.md`](docs/conventions.md) ([§17 checklist](docs/conventions.md#17-checklist-before-a-pull-request)) and against the design docs (assignment, architecture, data model, routing, editor, changes and scaling, glossary, ADRs, roadmap). Report what does not match and which docs must be updated; the `docs-writer` updates them.

## Running commands

Development happens in Docker ([`docs/development.md`](docs/development.md)). Run the toolchain inside the containers, from the repository root:

```sh
docker compose run --rm backend cargo fmt --all
docker compose run --rm backend cargo clippy --workspace --all-targets -- -D warnings
docker compose run --rm backend cargo test --workspace
docker compose run --rm frontend npm run lint
docker compose run --rm frontend npm run check
docker compose run --rm frontend npm test
```

Run the checks that cover the files you changed before you report the work as done, and report the real result.

## Git

- Work on a branch, never directly on `main` (see [conventions, section 14](docs/conventions.md#14-git)).
- Do not commit unless the user asks ([AI usage](docs/ai-usage.md#how-ai-is-used)).
- **Push only to open a pull request the user asked for**, and only the current feature branch: never push to `main`, never force-push. In every other case the author pushes.
- Commit messages follow Conventional Commits.

## AI log

Use of AI is recorded in [`docs/ai-usage.md`](docs/ai-usage.md), so supervisors can see which work is AI-assisted.

1. **When:** after every session in which the agent contributes something substantial (code, configuration, documentation, a design proposal or a review whose findings were used). Pure questions with no result in the repository need no entry.
2. **Where:** add a row to the table of the **current phase** (see the [roadmap](docs/roadmap.md)). If the phase has no table yet, add a `### Phase N: title (Month YYYY)` heading with the same three columns.
3. **What:** fill in every column:
   - `What`: the topic, with links to the files involved.
   - `AI contribution`: what the agent produced or proposed.
   - `Author's contribution`: what Michael Neys decided, asked for, changed or rejected. If he has not reviewed the result yet, write `To be reviewed`.
4. **Be accurate.** Never present a decision of the author as the AI's, or the other way round.
5. **Subagents do not log.** Only the main session adds the row.
6. Include the `docs/ai-usage.md` change in the same commit or pull request as the work it describes.
