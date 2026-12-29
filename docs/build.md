# Building Survey

The browser shell is a React + TypeScript web application. The Rust executable
serves its static assets and a health endpoint. No database or questionnaire UI
is required to run this shell.

## Prerequisites

- Rust stable with Cargo (edition 2024 support).
- Node.js 22.12+ or 24 LTS, with npm.
- A native linker and standard build tools for Rust.

## Build and run (macOS/Linux)

Run these commands from the repository root:

```sh
./scripts/build-app.sh
./dist/survey-app/survey-server
```

Open <http://127.0.0.1:3000/> in Chromium or another browser. The app runs
in a normal browser window for computer-use agents. The packaged directory
contains the executable and matching web assets; keep them together.
This is a web application, not a native macOS `.app` bundle.

The server listens on loopback by default. Set the `SURVEY_ADDR` environment
variable to select another listen address, and `SURVEY_UI_DIR` to override the
web assets directory. Do not expose this development-stage shell to untrusted
networks.

```sh
curl http://127.0.0.1:3000/healthz
# ok
```

## Develop and check

```sh
npm --prefix web ci
npm --prefix web run build
cargo fmt --all --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo run --locked --package survey-server
```

After building, run `./scripts/smoke-app.sh` to start the packaged application
on a temporary loopback port and verify its health route, HTML, JavaScript
and missing-path response. The smoke check uses curl.

Alternatively, `npm --prefix web run dev` runs the Vite development server with
a proxy for the backend health route (when the Rust server is running at its
default address).
