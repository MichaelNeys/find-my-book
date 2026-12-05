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
