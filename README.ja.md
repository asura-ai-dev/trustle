[English](README.md) | 日本語

# Trustle

[![CI](https://github.com/asura-ai-dev/trustle/actions/workflows/ci.yml/badge.svg)](https://github.com/asura-ai-dev/trustle/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**AI が書いた設計の抜け道を、コードを書く前に見つける。**

- **AI が書き、Trustle が全通り調べる。** 普段の言葉で伝えた要望を、AI が状態・操作・守る約束に書き起こします。Trustle は到達できる組み合わせをすべて調べ、約束が破れる最短の手順を返します。
- **コードを読まず、見て決める。** 図、流れの再生、触れると図が光る約束、AI の選択肢の見比べ。プログラミングをしない人でも、思ったとおりの設計かを確かめられます。
- **必要なら、その先まで。** Anthropic の [Rattle](https://github.com/anthropics/rattle) に渡して数学的に証明でき、hooks が「育つ設計手帖」を自動で更新します。

## 何が見つかるか

付属の例題 [`login-lock-buggy.trustle`](examples/login-lock-buggy.trustle) は、パスワードを 3 回間違えるとロックされる設計です。問題なさそうに見えますが、パスワードを再設定すると抜け道が開きます。

```mermaid
stateDiagram-v2
    direction LR
    state "未ログイン" as LoggedOut
    state "ロック中" as Locked
    state "ログイン中" as LoggedIn
    [*] --> LoggedOut
    LoggedOut --> LoggedOut: 1・2 回目の間違い
    LoggedOut --> Locked: 3 回目の間違い
    LoggedOut --> LoggedIn: 正しいパスワード
    LoggedIn --> LoggedOut: ログアウト
    Locked --> LoggedOut: 管理者が解除
    Locked --> LoggedIn: パスワード再設定（抜け道）
```

`trustle check` は「4回の操作で「3回失敗した状態ではログイン中にならない」に反します。」と報告し、1 手ずつの手順を返します。AI はそれを読んで設計を直せます。

> [!NOTE]
> 「決める場」と「育つ設計手帖」は、ブラウザの優先言語が日本語なら日本語、それ以外なら英語で表示します。ヘッダーの EN／JA ボタンで切り替えると選択が保存されます。URL に `?lang=en` または `?lang=ja` を付けると、保存した設定よりも優先されます。

## クイックスタート：30 秒で試す

### 1. インストール

```sh
curl -fsSL https://raw.githubusercontent.com/asura-ai-dev/trustle/main/tools/install.sh | sh
```

[インストーラー](tools/install.sh)は、GitHub の最新リリースから手元の環境に合う実行ファイルを `~/.local/bin` に置きます。同梱の 2 つのスキルは `~/.agents/skills` に置き、`~/.claude` や `~/.codex` があれば、その中の `skills` にも置きます。`~/.local/bin` に `PATH` を通しておいてください。実行ファイルの置き場所は `TRUSTLE_BIN_DIR` で変えられます。

ビルド済みの実行ファイルは **macOS（Apple Silicon / arm64）** と **Linux（x86_64、glibc 2.34 以降）** 向けに配布しています。Intel Mac、Linux arm64、Windows では、`cargo build --release` でソースからビルドして利用できます。

<details>
<summary><b>手元でビルドする場合</b>（時間は長めにかかります）</summary>

安定版の Rust、Node.js 22.12 以降、npm が必要です。Web の画面も一緒にビルドし、実行ファイルに埋め込みます。

```sh
git clone https://github.com/asura-ai-dev/trustle.git
cd trustle
cargo build --release --locked -p trustle-cli
```

Windows では `target\release\trustle.exe` を直接実行します。macOS と Linux では次のコマンドで実行ファイルとスキルをインストールします。

```sh
TRUSTLE_BINARY="$PWD/target/release/trustle" sh tools/install.sh
```

</details>

### 2. AI に「trustle-init」と話しかける

設定したいリポジトリで AI の CLI を開き、こう入力します。

> trustle-init

スキルが今の設定を調べ、何を入れるかを聞き、変更内容を見せます。承諾した項目だけを設定します。対象は hooks・育つ設計手帖・MCP と、使う場合は Rattle のサーバーです。

### 3. 抜け道を見てみる

```sh
curl -fsSLO https://raw.githubusercontent.com/asura-ai-dev/trustle/main/examples/login-lock-buggy.trustle
trustle serve --watch login-lock-buggy.trustle
```

リポジトリを clone した場合は `trustle serve --watch examples/login-lock-buggy.trustle` を実行します。

<http://127.0.0.1:3456/> を開いて「抜け道を再生」を押してください。図のそばに修正案が 2 つ並び、採用するとファイルに保存されます。

次は、自分の設計を AI に頼んでみてください。

> trustle で設計を確かめて。注文は発送前ならキャンセルできて、キャンセルした注文は絶対に発送されないようにしたい。図で見せて。

## 主な機能

### 全通り検査

到達できる状態と変数の組み合わせを、幅優先ですべて調べます。そのため、報告される抜け道は最短の手順です。届かない状態、行き止まり、行き先があいまいな操作や使われない操作、範囲外の値、常に真で何も確かめていない約束も見つけます。探索の上限（既定は 10 万通り・深さ 1,000）を超えた設計は、合格ではなく `incomplete`（未完了）になります。

### 図の上での編集と、AI の選択肢の見比べ

`trustle serve` は、図・守る約束・操作のお試しを 1 画面に出します。図の上で設計を編集でき、AI から 1〜4 個の案を並べてもらうこともできます。案はどれも検査済みで、いまの設計とも、別の案とも見比べられます。青は追加と変更、破線は比べる相手にだけある部分です。「この案を採用して反映」を押すまで、設計は変わりません。

### 育つ設計手帖

`trustle living` は、リポジトリの中の設計を、画面幅いっぱいのクラフト手帖風の 1 ページにまとめます。ライトとダークの両方に対応しています。

- **流れの再生**：代表的な道筋を、再生・一時停止・1 歩送りで図の上に追えます。
- **約束の連動**：約束に触れると（スマホではタップすると）、図の該当箇所が光ります。
- **版の記録**：設計の意味が変わったときだけ版が上がります。コメントだけの変更では上がりません。前回との違いも図に重ねられます。
- **検査を通ったものだけ**：エラーのある設計は保留し、注意のある設計には印を付けて載せます。

### 4 つの CLI の hooks

`trustle hooks` を入れると、AI が設計を書き換えたあとに手帖が自動で更新されます。Claude Code・Codex・`agy`・Grok と、Git の `pre-commit` に対応しています。hooks が証明や `git add` を実行することはありません。

### MCP サーバーと 2 つのスキル

1 つの実行ファイルに、13 個の [MCP ツール](#mcp)と 2 つのスキルが入っています。`trustle` は設計の作成・検査・確認を、`trustle-init` は最初の設定を受け持ちます。

### ブラウザだけで動く版

検査の部分は WebAssembly にもビルドできます。静的ファイルとして配信すれば、[サーバーなしで](#開発)検査と操作を試せます。

### Rattle による証明

設計から Rattle のコードと契約を生成し、[本家 Rattle で証明](#本家-rattle-で証明する)できます。

## コマンド一覧

どのコマンドにも `--json` を付けられます。

| コマンド | すること |
|---|---|
| `trustle spec` | AI 向けに 1 画面にまとめた、設計の書き方を出す |
| `trustle check <file>` | 抜け道を調べる。`--strict` は注意も失敗にする。上限は `--max-states` と `--max-depth` で変える |
| `trustle suggest <file>` | 再検査済みの修正案を最大 2 件出す |
| `trustle simulate <file> --events a,b` | 操作を順に行い、各時点の状態を出す |
| `trustle explain <file>` | 設計を日本語で説明する。`--format md` で Markdown にする |
| `trustle serve [file]` | 確認画面をポート 3456 で開く。`--watch` でファイルを監視し、保存もできる。`--options <json>` で AI の案を並べる |
| `trustle living <操作>` | 手帖の管理。`init`・`build`・`status`・`note`・`remove`・`serve`（ポート 3457）・`watch` |
| `trustle hooks <操作>` | `install`・`uninstall`・`status`。`--cli claude\|codex\|agy\|grok\|all`、`--git`、`--scope user\|project`、`--dry-run` を指定できる |
| `trustle export <file> --target lean\|rattle` | ひな形を生成する。`-o <dir>` でファイルに書き出す |
| `trustle prove <file>` | 証明を実行する。既定の `fake` は設計の検査をもう一度行うだけ |
| `trustle mcp` | 標準入出力で MCP サーバーを動かす。`--file <file>` で既定の設計を決める |
| `trustle skill <操作>` | 同梱スキルの `install`・`uninstall`・`print` |
| `trustle doctor` | 使える証明の環境を調べる |
| `trustle selftest` | 検査器そのものを、内蔵のテストで確かめる |

終了コードは、`0` が成功、`1` が設計のエラー・探索の未完了・証明の失敗、`2` が引数や設定の誤り、`3` が証明環境の不備・失敗・時間切れです。

### 手帖と hooks を手で設定する

```sh
trustle living init                            # このリポジトリの .trustle を登録する
trustle living serve                           # http://127.0.0.1:3457/
trustle hooks install --cli claude --dry-run   # 変更内容を見る。--dry-run を外すと反映する
trustle hooks uninstall --cli claude           # 元に戻す
```

`trustle living build` は `.trustle-living/index.html` も書き出します。サーバーなしで開けます。Codex の hooks は user 範囲にだけ入れられ、Codex の画面で本人の承認が必要です。

hooks の詳しい説明は [hooks の手引き](skills/trustle-init/references/cli-hooks-guide.md)、案を渡す JSON の形は [選択肢と確認画面の手引き](skills/trustle/references/options-and-review.md)にあります。

## MCP

```sh
claude mcp add trustle -- trustle mcp
codex mcp add trustle -- trustle mcp
```

CLI から `trustle` が見つからない場合は、実行ファイルの絶対パスを書いてください。

| ツール | すること |
|---|---|
| `get_spec`、`get_example` | 設計の書き方と例題を読む |
| `check_design` | 抜け道を調べる |
| `simulate_design` | 操作を順に行う |
| `explain_design` | 設計を日本語で説明する |
| `preview_url` | 確認画面のリンクを作る。MCP サーバーが動いている間だけ使える |
| `present_options`、`get_selection` | 案を人に見せ、選ばれた案を受け取る |
| `export_formal` | Lean / Rattle のひな形を生成する |
| `prove_design` | 証明を実行する |
| `living_status`、`living_build`、`living_url` | 手帖の状態を調べる、更新する、URL を得る |

ほかに、リソースが 4 件（`trustle://spec`、`trustle://examples/login-lock`、`trustle://examples/login-lock-buggy`、`trustle://living/ledger`）と、プロンプト `design_from_plain_japanese` があります。`trustle serve` の実行中は、同じツールを `POST /mcp` でも呼べます。この場合の `living_build` は、監視中のファイルに保存できるときだけ動きます。

## 本家 Rattle で証明する

Rattle は x86-64 の Linux でだけ動くため、証明は別の実行先（ワーカー）に任せます。**Trustle には Rattle 本体もそのイメージも含まれません。実行先は自分で用意します。** 基本の形は、鍵で SSH 接続できる Linux サーバーです。

1. サーバーに Docker Compose を入れ、`/opt/trustle-rattle` に `docker-compose.yml` を置きます。`rattle-prebuilt` という名前のサービスを定義し、その中の `/opt/rattle/rattle` に Rattle のソースを置いて、Bazel が動くようにします。
2. 接続先を指定し、接続を確かめてから証明します。

```sh
export TRUSTLE_SSH_HOST=user@your-host
trustle doctor --json
trustle prove examples/login-lock.trustle --target rattle --worker ssh --json
```

`trustle doctor` が Compose の環境を認識するのは、イメージのタグが `rattle-starter-rattle-prebuilt:local` のときだけです。`prove` はタグに左右されません。

| `proof_status` | 意味 |
|---|---|
| `PROVED` | 生成したすべての関数の契約・値の範囲・約束を、Rattle が証明した |
| `PROOF_FAILED` | Rattle が証明を退けた（`E301`）。どの関数か、わかる場合は証明できなかった条件も報告に出る |
| `TEMPLATE_CHECKED` | Lean か単体の `rattle build` がひな形を受け付けた。証明はされていない |
| `SIMULATED` | `fake` で実行した。証明はされていない |
| `WORKER_ERROR` | 実行先がない、つながらない、失敗した、または時間切れ |

| 環境変数 | 用途 |
|---|---|
| `TRUSTLE_SSH_HOST` | `--worker ssh` の接続先 |
| `TRUSTLE_RATTLE_COMPOSE_DIR` | Compose のフォルダの絶対パス。既定は `/opt/trustle-rattle` |
| `TRUSTLE_RATTLE_TIMEOUT_SECS` | 制限時間（1〜1800 秒）。既定は 180 |
| `TRUSTLE_DOCKER_IMAGE` | `--worker docker` で使うイメージ |

`--worker local` と `--worker docker` でも、実行先に `/opt/rattle/rattle` と Bazel があれば証明できます。

## 検査と証明でわかること・わからないこと

| | わかること | わからないこと |
|---|---|---|
| **検査**（`trustle check`） | 探索の上限の中で、設計上たどり着ける組み合わせが約束を破るか | 約束の書き方が正しいか。本番のアプリが設計どおりに動くか |
| **ひな形の生成**（`trustle export`） | 設計を Lean や Rattle のコードにした形 | 証明できたかどうか。Lean の定理は `sorry` を含む |
| **証明**（Rattle の `PROVED`） | 生成した関数が、契約・範囲・約束を満たすこと | 目標（`reachable`）に到達できるか。本番のコードと実行環境が正しいか |

`reachable` は、条件を一度でも満たせば達成になります。例題の `can_recover` でわかるのはログイン中に到達できることだけで、「ロックされたあとに」到達できることまでは確かめていません。

## セキュリティの注意

- **サーバーは手元だけで使ってください。** `trustle serve` と `trustle living serve` の既定の待ち受けは `127.0.0.1` で、認証はありません。`--host` で `trustle serve --watch` をネットワークに公開すると、接続できる人が監視中のファイルを書き換えられるおそれがあります。
- **共有リンクには設計の全文が入ります。** URL の中に圧縮して入れているだけで、暗号化はしていません。全文を読まれてよい相手にだけ渡してください。
- **証明の実行先には設計が送られます。** `ssh` では、生成したコードと契約をサーバーに送ります。信頼できるサーバーを使ってください。
- **Rattle は研究プレビューです。** 開発元は、セキュリティ監査を受けておらず、保守もしておらず、既知の穴があり、本番では使わないようにと説明しています。証明を頼りにする前に、[Rattle の注意書き](https://github.com/anthropics/rattle#security-considerations)を読んでください。
- **インストーラーはチェックサムを検証しません。** 各リリースに `SHA256SUMS.txt` を付けるので、必要なら自分で照合してください。

## 開発

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo run -p trustle-cli -- selftest --json
```

ブラウザだけで動く版のビルドとテスト：

```sh
rustup target add wasm32-unknown-unknown
npm --prefix web ci
npm --prefix web run build:static
cargo build -p trustle-cli
node tools/test-wasm.mjs
```

できた `web/dist-static` を、静的ファイルとして配信します。

| 場所 | 中身 |
|---|---|
| `crates/trustle-core`、`crates/trustle-check` | 設計の書式と、検査器 |
| `crates/trustle-cli` | CLI・HTTP サーバー・MCP サーバー・hooks |
| `crates/trustle-living` | 育つ設計手帖 |
| `crates/trustle-export`、`crates/trustle-worker` | Lean / Rattle への出力と、証明の実行先 |
| `crates/trustle-wasm`、`web` | WebAssembly 版と、TypeScript の画面 |
| `skills` | 同梱の 2 つのスキル |

## ライセンス

[MIT](LICENSE) · [第三者ライセンス一覧](THIRD-PARTY-NOTICES.md)
