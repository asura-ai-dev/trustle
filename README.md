# Trustle

非エンジニアが「AI の作った設計は、本当に自分の思っている通りか・変な抜け道がないか」を、**図・操作のお試し・日本語訳**で確かめられる道具。

**設計テキストの作成・検証・変換・MCP・HTTP API・CLI はすべて AI が使う前提**で設計し、人はブラウザの確認画面で見て触って納得するだけに絞る。

## ローカルで試す

Rust と Node.js（22.12 以降）、npm が必要です。初回のビルドで Web の依存を取得し、画面を実行ファイルに埋め込みます。

```sh
cargo build -p trustle-cli
target/debug/trustle serve --watch examples/login-lock-buggy.trustle
```

[確認画面](http://127.0.0.1:3456/) で「抜け道を再生」を押すと、3回間違えた後にパスワードを再設定するとログインできる様子を確認できます。修正版は `examples/login-lock.trustle` です。

共有リンクには設計の全文が入ります。同じ配信先を開ける人にだけ渡してください。サーバーに認証はありません。既定の公開範囲は手元の端末だけです。

## AI から使う

```sh
target/debug/trustle spec
target/debug/trustle check examples/login-lock.trustle --json
target/debug/trustle simulate examples/login-lock.trustle --events password_ng,password_ng --json
target/debug/trustle explain examples/login-lock.trustle --format md
target/debug/trustle mcp --file examples/login-lock.trustle
```

MCP は標準入出力と `serve` の `POST /mcp` に対応します。標準入出力の `preview_url` は MCP プロセスの稼働中に有効です。CLI は成功時に 0、設計エラー・探索打ち切りで 1、設定エラーで 2、外部コマンドの失敗で 3 を返します。警告も失敗にするには `check --strict` を使います。

手元のビルドをインストールする場合は `TRUSTLE_BINARY="$PWD/target/debug/trustle" sh tools/install.sh` を実行します。バイナリの既定の配置先は `~/.local/bin` です。同梱スキルの配置先は `skill install --help` で確認できます。

## 検査と証明の範囲

- 状態と変数の組み合わせを幅優先で調べます。変数の更新は同時です。同じ操作に複数の行き先がある場合、全探索ではすべてを調べます。手動操作では `enabled` の `transition` を使って `@番号` でも選べます。
- `reachable` は一度でも条件を満たすかを調べます。例題の `can_recover` はログイン状態への到達だけを表します。ロック解除後に限定して調べるには、ロックされた履歴を変数で持たせます。
- `export --target lean` の定理は `sorry` を含むひな形です。`--target rattle` は [Rattle の契約](https://github.com/anthropics/rattle/blob/main/rattle/docs/GUIDE.md) と AnTT のひな形を生成します。利用環境に合わせた import と証明の補完が必要です。
- `prove` の既定は `fake` で、設計の探索だけを行います。`local` では PATH 上の lean / rattle、`docker` では `TRUSTLE_DOCKER_IMAGE`、`ssh` では `TRUSTLE_SSH_HOST` を使います。外部コマンドが成功しても、ひな形の処理だけでは証明済みになりません。`doctor --json` で環境を確認できます。

## テストとブラウザ単体版

```sh
cargo test --workspace
cargo run -p trustle-cli -- selftest --json
rustup target add wasm32-unknown-unknown
npm --prefix web run build:static
node tools/test-wasm.mjs
```

`web/dist-static` を静的ファイルとして配信すると、ブラウザの中だけで検査と操作を試せます。

## 何を解くか

- AI がコードや設計を書く時代、非エンジニアにとって一番怖いのは「そもそも設計が自分の意図とズレていること」や「気づかない抜け道があること」。
- 形式検証（Lean や Anthropic の [Rattle](https://github.com/anthropics/rattle)）の仕様は専門の記法で書かれており、普通の人には読めない。
- Trustle は、**人が書式を一切覚えなくてよい**形を採る。AI が 1 画面分の説明書（`trustle spec`）を見て設計を書き、Trustle の全通りチェックが「具体的な抜け道手順」を返して AI が自分で直したあと、人がブラウザの図・クリックお試し・日本語訳で納得する。

## 構成の特徴

- **AI ファーストの全操作面**：CLI（JSON 出力＋修正ヒント付きエラー）・HTTP API・MCP（学ぶ / 組み立てる / 確かめる / 試す）・`SKILL.md` をすべて AI が扱いやすい形に統一。
- **1 本の実行ファイルに集約**：Rust 単一バイナリの中に、設計チェッカー・変換器・HTTP API・MCP・ブラウザ確認画面（TypeScript を埋め込み）をすべて入れる。
- **Rattle はワーカー分離**：普段の抜け道チェックと確認画面は Rust（Mac / Linux / ブラウザ）で即座に動き、本物の Rattle（x86-64 Linux 専用）による証明が必要なときだけ別ワーカー（Linux / Docker / VPS）へ逃がす。
