[English](CONTRIBUTING.md) | 日本語

# Trustle に参加する

不具合の報告、機能の要望、ドキュメントの改善や翻訳、テストの追加、不具合の修正、新機能の実装を歓迎します。日本語でも英語でも気軽にご参加ください。

## Issue を作る

まずは[既存の Issue](https://github.com/asura-ai-dev/trustle/issues) を検索し、同じ内容がなければ [新しい Issue](https://github.com/asura-ai-dev/trustle/issues/new/choose) を作ってください。

- **不具合の報告** — 期待した動き、実際に起きたこと、再現手順を教えてください。できれば、再現に必要な部分だけを残した `.trustle` の例も添えてください。[ログインの例題](examples/login-lock-buggy.trustle)をもとにしても構いません。
- **機能の要望** — 何をしようとして、どこで困ったか、どうなると助かるかを教えてください。

Issue は公開されます。例やログ、スクリーンショットからは非公開の情報を取り除いてください。Trustle の共有リンクには設計の全文が入ります。

## 開発の準備

まず Trustle を試すには、[README](README.ja.md) をご覧ください。**macOS（Apple Silicon / arm64）** と **Linux（x86_64、glibc 2.34 以降）** 向けのビルド済み実行ファイルと、それ以外の環境でソースからビルドする手順を案内しています。

コードを変更するには、リポジトリをフォークし、自分のフォークを clone して `main` から作業用ブランチを作ります。安定版の Rust（rustfmt と Clippy を含む）、Node.js 22.12 以降、npm を用意してください。以下のコマンドはリポジトリのルートで実行します。

### 手元での確認

Cargo は TypeScript で書かれた画面を Vite でビルドし、CLI に埋め込みます。先に Web 側の依存パッケージを入れてください。

```sh
npm --prefix web ci
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo run -p trustle-cli -- selftest --json
npm --prefix web run build
```

[CI](.github/workflows/ci.yml) では、`Cargo.lock` を変更せずに検証するため、`cargo clippy`、`cargo test`、`cargo run` に `--locked` を付けています。

### ブラウザでの確認（任意）

clone した直後に、CLI に埋め込む画面とブラウザだけで動く版の両方をビルドする手順です。上の「手元での確認」が済んでいれば、ターゲットの追加と `build:static` だけで十分です。

```sh
rustup target add wasm32-unknown-unknown
npm --prefix web ci && npm --prefix web run build && npm --prefix web run build:static
```

どちらのブラウザテストにも Playwright と Chromium が必要です。まだ入っていなければ、リポジトリのルートで次のコマンドを実行してください。

```sh
npm install --no-save --package-lock=false playwright
npx playwright install chromium
```

変更した箇所に応じてテストを選んでください。

```sh
# ブラウザだけで動く版（build:static のあとにデバッグ版の CLI と比較）
cargo build -p trustle-cli
node tools/test-wasm.mjs

# 育つ設計手帖（リリース版の CLI を使用）
cargo build --release --locked -p trustle-cli
node tools/test-living.mjs
```

## プルリクエストを出す

1. 大きな変更は、作業を始める前に Issue で進め方を相談してください。プルリクエスト（PR）ごとに目的を 1 つに絞ります。
2. 不具合を修正するときは、できれば再発を検知するテストを追加してください。ドキュメントや翻訳を変更したときは、リンクを確認し、英語版と日本語版を読み比べてください。
3. 作業用ブランチを自分のフォークに push し、`main` に向けて PR を出します。変更内容と理由、関連する Issue があればそのリンク、確認したことと結果を書いてください。

AI の支援を受けて書いたコードも、変更内容を自分で理解し、関連するテストに通っていれば歓迎します。

## ライセンス

PR を提出すると、その内容をこのリポジトリの [MIT ライセンス](LICENSE) のもとで提供することに同意したものとします。
