English | [日本語](CONTRIBUTING.ja.md)

# Contributing to Trustle

We welcome bug reports, feature requests, documentation, translations, tests, bug fixes and new features. Feel free to write in English or Japanese.

## Open an issue

Search [existing issues](https://github.com/asura-ai-dev/trustle/issues) first. If you don't find a match, [open an issue](https://github.com/asura-ai-dev/trustle/issues/new/choose).

- **Bug reports** — Tell us what you expected, what happened and how to reproduce it. If you can, include a small `.trustle` example. You can start with [the login example](examples/login-lock-buggy.en.trustle).
- **Feature requests** — Describe what you're trying to do, where you get stuck and what would help.

Issues are public. Remove private information from examples, logs and screenshots. Trustle share links contain the entire design.

## Set up for development

To try Trustle, the [README](README.md) covers prebuilt binaries for **macOS (Apple Silicon / arm64)** and **Linux (x86_64, glibc 2.34+)**, and source builds for other platforms.

To work on the code, fork the repository, clone your fork and create a branch from `main`. Install stable Rust with rustfmt and Clippy, Node.js 22.12 or newer, and npm. Run the commands below from the repository root.

### Local checks

Cargo builds the TypeScript UI with Vite and embeds it in the CLI. Install the web dependencies first.

```sh
npm --prefix web ci
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo run -p trustle-cli -- selftest --json
npm --prefix web run build
```

[CI](.github/workflows/ci.yml) also passes `--locked` to `cargo clippy`, `cargo test` and `cargo run` to keep `Cargo.lock` unchanged.

### Optional browser checks

To build both the embedded UI and the browser-only version from a fresh checkout, run the following. If you've already run the local checks, only the target and `build:static` are needed.

```sh
rustup target add wasm32-unknown-unknown
npm --prefix web ci && npm --prefix web run build && npm --prefix web run build:static
```

Both browser tests need Playwright and Chromium. If you don't have them yet, install them from the repository root.

```sh
npm install --no-save --package-lock=false playwright
npx playwright install chromium
```

Run the test for the part you changed.

```sh
# Browser-only version (after build:static), compared with the debug CLI
cargo build -p trustle-cli
node tools/test-wasm.mjs

# Living design notebook, using the release CLI
cargo build --release --locked -p trustle-cli
node tools/test-living.mjs
```

## Open a pull request

1. For a large change, discuss the approach in an issue before you start. Keep each pull request (PR) focused on one goal.
2. Add a regression test for a bug fix when possible. For documentation or translations, check the links and compare the English and Japanese versions.
3. Push your branch to your fork and open a PR against `main`. Explain what changed and why, link any related issue and list the checks you ran and their results.

AI-assisted code is welcome if you understand the changes and the relevant tests pass.

## License

By submitting a PR, you agree to provide your contribution under this repository's [MIT License](LICENSE).
