# Development

Development happens entirely in **Docker containers**. The host only needs Git, Docker and Docker Compose; Rust, Node.js and `wasm-pack` run in containers. The environment behaves the same everywhere, and a supervisor or jury can start the project with a single command.

## Requirements

- Docker Engine 24+ (or Docker Desktop) with Docker Compose v2
- Git

## Services

| Service | Base image | Task | Port |
| --- | --- | --- | --- |
| `backend` | [`docker/rust.Dockerfile`](../docker/rust.Dockerfile) (`rust`) | Axum server, rebuilt and restarted on changes (`cargo watch`) | 8080 |
| `wasm` | [`docker/rust.Dockerfile`](../docker/rust.Dockerfile) (`rust`) | Rebuilds `crates/wasm` with `wasm-pack` into `frontend/src/lib/wasm` when `wasm`, `routing` or `core` changes | — |
| `frontend` | [`docker/node.Dockerfile`](../docker/node.Dockerfile) (`node`) | SvelteKit dev server (Vite) with hot reload; proxies `/api` to `backend` | 5173 |

`backend` and `wasm` share one image (Rust with `rustfmt`, `clippy`, the `wasm32-unknown-unknown` target, `cargo-watch`, `wasm-pack` and `sqlx-cli`). The images contain only tools; the source code is bind-mounted.

SQLite needs no service of its own. The backend opens one database for all tenants, `data/fmx.sqlite` ([ADR 0007](adr/0007-one-database-for-all-tenants.md)), and creates it on first start.

The first `docker compose up --build` takes a few minutes: the Rust image compiles `cargo-watch` and `wasm-pack`, and the backend compiles all dependencies. After that, the caches in the named volumes make restarts fast.

### Volumes

- Source code as a bind mount, so changes are visible immediately.
- Named volumes, separate for `backend` and `wasm`, for the Cargo registry and the build output (`CARGO_TARGET_DIR=/target`, outside the bind mount). They are separate because Cargo's locks do not work across containers, so two containers sharing them break on parallel builds. Also volumes for the `wasm-pack` cache and `node_modules`. Builds stay fast and do not clash with a build on the host.
- `docker compose down -v` removes these volumes; the next start rebuilds from scratch.

### File ownership

The containers run as a non-root user, so files they write into the bind mount (such as the generated wasm package) belong to you. The Rust image creates that user with UID/GID 1000 by default; if your host user has a different ID, build with `UID=$(id -u) GID=$(id -g) docker compose build`. The Node image uses its built-in `node` user (UID 1000).
- `data/` for the SQLite database; listed in `.gitignore`.

### Environment variables

| Variable | Used by | Default | Meaning |
| --- | --- | --- | --- |
| `DATABASE_URL` | server, `seed`, `sqlx-cli`, `sqlx` compile-time checks | `sqlite:data/fmx.sqlite` | The SQLite database |
| `PORT` | server | `8080` | Port the API listens on |
| `RUST_LOG` | server | `info` | Log filter, e.g. `info,server=debug` |
| `SQLX_OFFLINE` | CI | — | `true`: check queries against `.sqlx/` instead of a database |
| `API_URL` | frontend dev server | `http://localhost:8080` | Where Vite proxies `/api` to |

Our own settings get the `FMX_` prefix ([conventions](conventions.md#33-names-outside-the-code)); there are none yet.

## Database and migrations

- The migrations live in [`crates/server/migrations/`](../crates/server/migrations/) and are compiled into the binary with `sqlx::migrate!`. **The server runs the missing ones on every start**, so a fresh checkout or an emptied `data/` needs no extra step. `seed` will do the same.
- The migrations only create the schema; a fresh database has no tenants. The demo tenant and its route profiles come from `seed`, so a production database never contains demo data.
- Migrations are **forward-only**: a mistake is fixed with a new migration, or during development by deleting `data/fmx.sqlite`.
- Never change a migration that is already on `main`. `sqlx` stores a checksum of every migration it ran and refuses to start when one has changed.
- Points in time are stored as UTC text in ISO 8601; see [data model: time](data-model.md#time).

## Crate names

The workspace packages are `fmx-core`, `fmx-routing`, `fmx-server` and `fmx-wasm` (in `crates/`). In code, `fmx-core` is imported as `core_types`, because `core` is the name of Rust's built-in library. Dependencies between the crates are added as code needs them; the allowed direction is `routing -> core`, `server -> core, routing`, `wasm -> core, routing`.

## Common commands

```sh
# start everything
docker compose up --build

# follow the logs of one service
docker compose logs -f backend

# run the Rust workspace checks
docker compose run --rm backend cargo test --workspace
docker compose run --rm backend cargo clippy --workspace --all-targets -- -D warnings
docker compose run --rm backend cargo fmt --all

# build the WebAssembly package once (the `wasm` service does this on every change)
docker compose run --rm wasm wasm-pack build crates/wasm --target web --out-dir ../../frontend/src/lib/wasm

# add a new migration (the server runs it on the next start)
docker compose run --rm backend sqlx migrate add --source crates/server/migrations <description>

# refresh the query cache for CI after changing a query or migration
# (only once the code uses the query! macros)
docker compose run --rm backend cargo sqlx prepare --workspace

# start with an empty database
rm data/fmx.sqlite*

# load a test building into the database
docker compose run --rm backend cargo run --bin seed -- fixtures/test-building.json

# generate a large building and catalogue for scale tests
docker compose run --rm backend cargo run --release --bin generate -- \
    --aisles 40 --racks-per-side 20 --floors 4 --items 1000000 \
    > fixtures/generated/warehouse.json

# frontend checks
docker compose run --rm frontend npm run check
docker compose run --rm frontend npm run lint
docker compose run --rm frontend npm test
docker compose run --rm frontend npm run format   # fix formatting

# add a frontend package (installs into the node_modules volume)
docker compose run --rm frontend npm install <package>

# stop everything and wipe the database
docker compose down -v
```

## Test data

The admin forms only arrive in phase 7, but test data is needed from phase 1 on. It comes from **fixtures**: test buildings stored as JSON in the same format as the [offline snapshot](architecture.md#offline-operation).

| Source | What | Used for |
| --- | --- | --- |
| `fixtures/test-building.json` | Small hand-made building: floors 2 (entrance), 3 and 4, a 3.5 mezzanine, stairs, an elevator, a ramp, a step in a corridor with a display case behind it, a few aisles, a head rack and a table, plus a handful of books | Router unit tests, seeding the development database, demo |
| `fixtures/*.json` (further) | Small buildings for one specific case each (e.g. mezzanine reachable only by stairs) | Targeted router tests |
| `generate` binary | Large building and catalogue, generated from parameters | Scale tests, the warehouse demo (phase 8) |
| `seed` binary | The demo tenant and its default route profiles, together with the test building | The development database |

Why JSON fixtures instead of hand-written `.sql` files:

- **One file, three uses.** The `routing` tests read the fixture directly, without a database; `seed` loads the same file into SQLite; and the snapshot format gets tested along the way.
- **Fewer mistakes.** In SQL every edge has to reference two node IDs by hand. In the fixture, objects refer to each other by readable keys (`"f3-k-near"`), and loading the fixture reports a key that does not exist. `seed` maps the keys to database IDs ([architecture: snapshot format](architecture.md#snapshot-format)).
- **Shared logic.** `generate` uses the same numbering and layout rules as the aisle generator in the editor, so the scale tests exercise realistic buildings.

A variation of the test building does not need its own file: a test loads `test-building.json` and changes the snapshot in memory before it routes. The planned variants for the router tests in phase 2 ([routing: testing](routing.md#testing)):

- **Mezzanine without its ramp:** remove the edge `f3-mezzanine-ramp`. The elevator skips 3.5, so a wheelchair can no longer reach rack Z01.
- **Elevator stop on the mezzanine:** add a `connector` node of `lift` on `mezzanine` at (2, 9), the elevator's position on every floor, with elevator edges to the stops on 3 and 4.
- **Ramp next to the step:** add a `ramp` edge parallel to `f2-step`. The display case D01 behind the step is deliberately unreachable by wheelchair in the base building, so this variant shows the ramp lifting that.

A separate fixture is only worth it for a building that differs throughout.

Generated files go into `fixtures/generated/`, which is in `.gitignore`; only the command that produces them is versioned.

### Inspecting the database

SQLite is a single file in `data/`, so no database container is needed. Open it on the host with DB Browser for SQLite, a SQLite extension in VS Code, or `sqlite3`. A web viewer such as `sqlite-web` can be added later under a separate Compose profile (`docker compose --profile tools up`) if that turns out to be useful.

**Careful with manual edits.** The server keeps the graph in memory and only reloads it on publish. After editing nodes or edges directly in the database, restart the backend; otherwise routes are still computed on the old graph. Items and placements are read per request and are not affected.

## Production image

Besides the development environment there will be a multi-stage production image:

1. Build WebAssembly with `wasm-pack`.
2. Build the frontend statically (SvelteKit `adapter-static` or `adapter-node`).
3. Build the backend in release mode.
4. Final image: only the server binary and the built frontend, on a small base (e.g. `debian-slim` or `distroless`).

## Working agreements

The full code and Git conventions are in [conventions.md](conventions.md). In short:

- **Branches:** `main` always works. Work on a separate branch per phase or feature and merge through a pull request; CI must pass before merging.
- **Commits:** [Conventional Commits](https://www.conventionalcommits.org/) in the imperative mood, e.g. `feat(routing): add wheelchair profile`.
- **Formatting and linting:** `cargo fmt`, `cargo clippy -- -D warnings`, Prettier and ESLint for the frontend.
- **Tests:** the router has unit tests on the test building; every router bug first gets a failing test.
- **WebAssembly bundle:** check its size on every build; `routing` must not gain database or network dependencies.
- **UI text:** never hard-coded in components; always through message keys (with an i18n library such as Paraglide), so tenant labels and extra languages need no code changes.
- **Documentation:** a material design change gets an [ADR](adr/).

## Continuous integration

GitHub Actions ([`.github/workflows/main.yml`](../.github/workflows/main.yml)) runs on every push to and pull request against `main`. It runs directly on the GitHub runner with caching instead of in the development containers, which is faster; the tool versions are the same.

| Job | Checks |
| --- | --- |
| `rust` | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `wasm-pack build crates/wasm` |
| `frontend` | `npm ci`, lint, type check, tests, build |

Notes:

- `sqlx` checks queries against the schema at compile time, but CI has no database. Once the first `query!` macro exists, run `cargo sqlx prepare` locally after changing a query or migration and commit the `.sqlx/` directory; CI builds with `SQLX_OFFLINE=true`. Until then the code uses only `sqlx::query`, which needs no cache.
- Once the frontend imports the WebAssembly package, the `frontend` job must build it first (or take it over as an artifact from the `rust` job).
- CI must pass before a pull request is merged into `main`.
