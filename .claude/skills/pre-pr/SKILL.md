---
name: pre-pr
description: Checks the current branch before a pull request - runs the Rust and frontend checks in Docker, starts the conventions-reviewer and design-reviewer agents in parallel and checks the docs/ai-usage.md entry of this work. Run it with /pre-pr [base-branch].
disable-model-invocation: true
---

Check the current branch before it becomes a pull request. Report the findings; do not fix, commit or push anything until the user says which findings to fix.

## 1. Context

- Base branch: the argument if one was given (`$ARGUMENTS`), otherwise `main`. For a stacked branch the base is the branch it builds on.
- Run `git branch --show-current`, `git status --short`, `git log --oneline <base>..HEAD` and `git diff --stat <base>...HEAD`.
- Note the current phase from `docs/roadmap.md`.

## 2. Automatic checks

Run at the repository root, inside the containers, and keep the result of each:

```sh
docker compose run --rm backend cargo fmt --all --check
docker compose run --rm backend cargo clippy --workspace --all-targets --locked -- -D warnings
docker compose run --rm backend cargo test --workspace --locked
docker compose run --rm frontend npm run lint
docker compose run --rm frontend npm run check
docker compose run --rm frontend npm test
```

If `crates/wasm`, `crates/routing` or `crates/core` changed, also run:

```sh
docker compose run --rm wasm wasm-pack build crates/wasm --target web --release --out-dir ../../frontend/src/lib/wasm
```

If the branch only changes Markdown files, skip the checks and say so in the report.

## 3. Reviews

Start both agents **in parallel**, in one message, with the same prompt: the base branch, the current roadmap phase, the list of changed files (from step 1 plus uncommitted changes) and the result of step 2, so they do not run the checks again.

- `conventions-reviewer`
- `design-reviewer`

## 4. AI log

Check `docs/ai-usage.md` yourself; the agents do not:

- The work on this branch that the AI contributed to has a row in the table of the current phase.
- Every column is filled in: `What` (with links to the files), `AI contribution` and `Author's contribution`. `Author's contribution` may say `To be reviewed`.
- No decision of the author is presented as the AI's, or the other way round.
- The `docs/ai-usage.md` change is part of this branch.

## 5. Report

Give one combined report:

1. The results of step 2 (pass or fail, with the failing output).
2. **Must fix**, then **should fix**, then **docs to update**, each finding with `file:line`, the rule or document, and the fix. Merge duplicate findings of the two agents.
3. Missing or wrong items in the AI log.

End by asking which findings to fix.
