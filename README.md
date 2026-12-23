English | [日本語](README.ja.md)

# Trustle

[![CI](https://github.com/asura-ai-dev/trustle/actions/workflows/ci.yml/badge.svg)](https://github.com/asura-ai-dev/trustle/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Find the loopholes in an AI-written design before anyone writes the code.**

- **AI writes, Trustle checks.** Your AI agent turns a plain-language request into states, actions and promises. Trustle walks through every reachable combination and returns the shortest path to any broken promise.
- **You decide by looking, not by reading code.** Diagrams, flow playback, promises that light up on the diagram, and side-by-side AI options let people who don't program confirm that the design is what they meant.
- **Go further when it matters.** Hand the design to Anthropic's [Rattle](https://github.com/anthropics/rattle) for a mathematical proof, and let hooks keep a living design notebook up to date.

## What it catches

The bundled sample, [`login-lock-buggy.trustle`](examples/login-lock-buggy.trustle), locks an account after three wrong passwords. It looks reasonable until someone resets the password:

```mermaid
stateDiagram-v2
    direction LR
    [*] --> LoggedOut
    LoggedOut --> LoggedOut: wrong password, 1st and 2nd
    LoggedOut --> Locked: wrong password, 3rd
    LoggedOut --> LoggedIn: correct password
    LoggedIn --> LoggedOut: log out
    Locked --> LoggedOut: admin unlocks
    Locked --> LoggedIn: password reset (loophole)
```

`trustle check` reports that four actions (wrong, wrong, wrong, reset) break the promise "never logged in after three failures", and returns each step so the AI can fix it.

> [!NOTE]
> Both browser views default to Japanese if your browser's preferred language is Japanese, and to English otherwise. Use the EN/JA button in the header to save your preference, or add `?lang=en` or `?lang=ja` to the URL to override it. CLI messages and bundled skills are in Japanese. JSON keys, diagnostic codes and MCP tool names are in English.

## Quickstart: try it in 30 seconds

### 1. Install

```sh
curl -fsSL https://raw.githubusercontent.com/asura-ai-dev/trustle/main/tools/install.sh | sh
```

The [installer](tools/install.sh) downloads the binary for your machine from the latest GitHub Release into `~/.local/bin`. It also installs the two bundled skills into `~/.agents/skills`, and into `~/.claude/skills` and `~/.codex/skills` if you have `~/.claude` or `~/.codex`. Make sure `~/.local/bin` is on your `PATH`. Set `TRUSTLE_BIN_DIR` to put the binary somewhere else.

Prebuilt binaries are available for **macOS (Apple Silicon / arm64)** and **Linux (x86_64, glibc 2.34+)**. On Intel Macs, Linux arm64 and Windows, build from source with `cargo build --release`.

<details>
<summary><b>Build from source instead</b> (takes longer)</summary>

You need stable Rust, Node.js 22.12 or newer, and npm. The build also compiles the web UI and embeds it in the binary.

```sh
git clone https://github.com/asura-ai-dev/trustle.git
cd trustle
cargo build --release --locked -p trustle-cli
```

On Windows, run `target\release\trustle.exe` directly. On macOS and Linux, install the binary and bundled skills with the following command.

```sh
TRUSTLE_BINARY="$PWD/target/release/trustle" sh tools/install.sh
```

</details>

### 2. Say `trustle-init` to your AI agent

Open your agent in the repository you want to set up and type:

> trustle-init

The skill looks at your current setup, asks what you want, shows you what will change, and only then sets up the hooks, the living design notebook, MCP and, if you want it, a Rattle server.

### 3. See a loophole

```sh
curl -fsSLO https://raw.githubusercontent.com/asura-ai-dev/trustle/main/examples/login-lock-buggy.trustle
trustle serve --watch login-lock-buggy.trustle
```

If you cloned the repository, run `trustle serve --watch examples/login-lock-buggy.trustle` instead.

Open <http://127.0.0.1:3456/> and press **Replay issue**. Two suggested fixes appear next to the diagram, and adopting one saves it to the file.

Then try your own idea with your agent:

> Use trustle to check this design: an order can be cancelled until it ships, and a cancelled order must never ship. Show me the diagram.

## Features

### Exhaustive check

Trustle searches every reachable combination of states and variables, breadth first, so the loophole it reports is a shortest one. It also reports unreachable states, dead ends, ambiguous or unused actions, out-of-range values, and promises that are always true and therefore check nothing. If a design exceeds the search limits (100,000 combinations and a depth of 1,000 by default), the result is `incomplete`, never a pass.

### Edit on the diagram and compare AI options

`trustle serve` shows the diagram, the promises and a try-it-yourself panel. You can edit the design on the diagram, or have your AI present one to four options. Each option is checked, and you can compare it with the current design or with another option: additions and changes in blue, parts that exist only on the other side as dashed lines. Nothing changes until you press **Adopt this option**.

### A living design notebook

`trustle living` collects the designs in a repository into one full-width, notebook-style page with light and dark themes.

- **Flow playback**: play, pause or step through representative routes on the diagram.
- **Linked promises**: hover over or tap a promise to light up the matching part of the diagram.
- **Versions**: a new version is recorded when a design's meaning changes, not when only comments change. You can overlay the differences from the previous version.
- **Checked designs only**: a design with errors is held back. A design with warnings is published with a mark.

### Hooks for four CLIs

`trustle hooks` updates the notebook after your agent edits a design. It supports Claude Code, Codex, `agy` and Grok, plus a Git `pre-commit` hook. The hooks never run proofs or `git add`.

### MCP server and two skills

One binary provides 13 [MCP tools](#mcp) and two agent skills. `trustle` writes, checks and reviews designs. `trustle-init` handles the first-time setup.

### Browser-only version

The checker also compiles to WebAssembly. You can host the static build anywhere and check designs [without a server](#development).

### Proof with Rattle

Trustle can generate Rattle code and contracts from a design and [have Rattle prove them](#proving-a-design-with-rattle).

## Commands

Every command accepts `--json`.

| Command | What it does |
|---|---|
| `trustle spec` | Print the one-page guide to the design format, written for AI agents |
| `trustle check <file>` | Search for loopholes. `--strict` also fails on warnings. `--max-states` and `--max-depth` change the limits |
| `trustle suggest <file>` | Suggest up to two fixes, rechecked by Trustle |
| `trustle simulate <file> --events a,b` | Run actions in order and show the state after each one |
| `trustle explain <file>` | Describe the design in plain Japanese. `--format md` prints Markdown |
| `trustle serve [file]` | Open the review page on port 3456. `--watch` follows the file and allows saving. `--options <json>` shows AI options |
| `trustle living <action>` | Manage the notebook: `init`, `build`, `status`, `note`, `remove`, `serve` (port 3457), `watch` |
| `trustle hooks <action>` | `install`, `uninstall` or `status`. Options: `--cli claude\|codex\|agy\|grok\|all`, `--git`, `--scope user\|project`, `--dry-run` |
| `trustle export <file> --target lean\|rattle` | Generate a template. `-o <dir>` writes it to files |
| `trustle prove <file>` | Run a proof. The default worker, `fake`, only repeats the design check |
| `trustle mcp` | Start the MCP server on standard input and output. `--file <file>` sets a default design |
| `trustle skill <action>` | `install`, `uninstall` or `print` the bundled skills |
| `trustle doctor` | Show which proof environments are available |
| `trustle selftest` | Run the built-in checks of the checker itself |

Exit codes: `0` success, `1` design error, incomplete search or failed proof, `2` invalid arguments or configuration, `3` proof worker unavailable, failed or timed out.

### Set up the notebook and hooks by hand

```sh
trustle living init                            # register the .trustle files in this repository
trustle living serve                           # http://127.0.0.1:3457/
trustle hooks install --cli claude --dry-run   # show the change; remove --dry-run to apply it
trustle hooks uninstall --cli claude           # undo
```

`trustle living build` also writes the notebook to `.trustle-living/index.html`, which opens without a server. Codex hooks can only be installed with user scope, and you need to approve them in Codex.

The [hooks guide](skills/trustle-init/references/cli-hooks-guide.md) and the [JSON format for `--options`](skills/trustle/references/options-and-review.md) are documented in Japanese.

## MCP

```sh
claude mcp add trustle -- trustle mcp
codex mcp add trustle -- trustle mcp
```

If `trustle` isn't on the `PATH` of your agent, use the full path to the binary.

| Tool | What it does |
|---|---|
| `get_spec`, `get_example` | Read the design format and the examples |
| `check_design` | Search for loopholes |
| `simulate_design` | Run actions in order |
| `explain_design` | Describe the design in Japanese |
| `preview_url` | Create a link to the review page. It works while the MCP server is running |
| `present_options`, `get_selection` | Show design options to a person and read their choice |
| `export_formal` | Generate a Lean or Rattle template |
| `prove_design` | Run a proof |
| `living_status`, `living_build`, `living_url` | Check, update and link to the notebook |

The server also offers four resources (`trustle://spec`, `trustle://examples/login-lock`, `trustle://examples/login-lock-buggy` and `trustle://living/ledger`) and one prompt, `design_from_plain_japanese`. While `trustle serve` is running, the same tools are available at `POST /mcp`. There, `living_build` works only when the page can save to a watched file.

## Proving a design with Rattle

Rattle runs only on x86-64 Linux, so Trustle sends the proof to a worker. **Trustle doesn't include Rattle or a Rattle image. You prepare the worker yourself.** The usual setup is a Linux server that you can reach over SSH with a key:

1. Install Docker Compose on the server and put a `docker-compose.yml` in `/opt/trustle-rattle`. It must define a service named `rattle-prebuilt`, with the Rattle source in `/opt/rattle/rattle` and a working Bazel.
2. Point Trustle at the server, check the connection, and run the proof:

```sh
export TRUSTLE_SSH_HOST=user@your-host
trustle doctor --json
trustle prove examples/login-lock.trustle --target rattle --worker ssh --json
```

`trustle doctor` recognizes the Compose setup only if its image is tagged `rattle-starter-rattle-prebuilt:local`. `prove` doesn't depend on the tag.

| `proof_status` | Meaning |
|---|---|
| `PROVED` | Rattle proved the contracts, value ranges and promises of every generated function |
| `PROOF_FAILED` | Rattle rejected a proof (`E301`). The report names the function and, when Rattle gives one, the goal that failed |
| `TEMPLATE_CHECKED` | Lean, or a standalone `rattle build`, accepted the template. Nothing is proved |
| `SIMULATED` | The `fake` worker ran. Nothing is proved |
| `WORKER_ERROR` | The worker is missing, unreachable, failed or timed out |

| Variable | Use |
|---|---|
| `TRUSTLE_SSH_HOST` | Destination for `--worker ssh` |
| `TRUSTLE_RATTLE_COMPOSE_DIR` | Absolute path of the Compose folder. Default: `/opt/trustle-rattle` |
| `TRUSTLE_RATTLE_TIMEOUT_SECS` | Time limit from 1 to 1800 seconds. Default: 180 |
| `TRUSTLE_DOCKER_IMAGE` | Image for `--worker docker` |

`--worker local` and `--worker docker` can also prove a design if `/opt/rattle/rattle` and Bazel exist where they run.

## What the results do and don't tell you

| | It tells you | It doesn't tell you |
|---|---|---|
| **Check** (`trustle check`) | Whether any reachable combination in the design breaks a promise, within the search limits | Whether you wrote down the right promises, or whether your real application follows the design |
| **Export** (`trustle export`) | What the design looks like as Lean or Rattle code | That anything is proved. The Lean theorems contain `sorry` |
| **Proof** (`PROVED` from Rattle) | That the generated functions meet their contracts, ranges and promises | That goals (`reachable`) can be reached, or that your production code and its environment are correct |

A `reachable` goal is met if its condition holds at least once. In the sample, `can_recover` therefore shows only that the logged-in state can be reached, not that it can be reached after a lock.

## Security

- **Keep the servers local.** `trustle serve` and `trustle living serve` listen on `127.0.0.1` by default and have no authentication. If you use `--host` to expose `trustle serve --watch` on a network address, anyone who can reach it may be able to change the watched file.
- **Share links contain the whole design.** The design text is compressed into the URL, not encrypted. Send links only to people who may read all of it.
- **Proof workers receive your design.** The `ssh` worker sends the generated code and contracts to the server. Use a server you trust.
- **Rattle is a research preview.** Its authors say it isn't security audited or maintained, has known holes, and shouldn't be used in production. Read [its security notes](https://github.com/anthropics/rattle#security-considerations) before relying on a proof.
- **The installer doesn't verify checksums.** Each release includes `SHA256SUMS.txt` so that you can compare them yourself.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo run -p trustle-cli -- selftest --json
```

To build and test the browser-only version:

```sh
rustup target add wasm32-unknown-unknown
npm --prefix web ci
npm --prefix web run build:static
cargo build -p trustle-cli
node tools/test-wasm.mjs
```

Serve `web/dist-static` with any static file server.

| Path | Contents |
|---|---|
| `crates/trustle-core`, `crates/trustle-check` | The design format, and the checker |
| `crates/trustle-cli` | The CLI, HTTP server, MCP server and hooks |
| `crates/trustle-living` | The living design notebook |
| `crates/trustle-export`, `crates/trustle-worker` | Lean and Rattle output, and the proof workers |
| `crates/trustle-wasm`, `web` | The WebAssembly build, and the TypeScript UI |
| `skills` | The two bundled agent skills |

## License

[MIT](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.md)
