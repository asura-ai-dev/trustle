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

MCP は標準入出力と `serve` の `POST /mcp` に対応します。標準入出力の `preview_url` は MCP プロセスの稼働中に有効です。CLI は成功時に 0、設計エラー・探索打ち切り・証明失敗で 1、引数などの設定エラーで 2、ワーカーの設定漏れ・接続障害・タイムアウトで 3 を返します。警告も失敗にするには `check --strict` を使います。

手元のビルドをインストールする場合は `TRUSTLE_BINARY="$PWD/target/debug/trustle" sh tools/install.sh` を実行します。バイナリの既定の配置先は `~/.local/bin` です。導入が終わったら、AI に「trustle-init」と話しかけると初期設定を対話で進められます。

## 同梱スキル

AI 向けの手順書を 2 つ同梱しています。どちらも段階的開示の構成で、普段読み込まれるのは入口の `SKILL.md`（80〜120 行）だけです。細かい手順は `references/*.md` に分け、`SKILL.md` の参照表に書いた場面になったときだけ AI が開きます。

| スキル | 役割 | `references/` |
|---|---|---|
| `trustle` | 設計を書いて抜け道を検査し、図で確認してもらい、必要なら本家 Rattle で証明する | `design-and-spec.md`（書き方と検査結果の読み方）、`options-and-review.md`（案の比較と確認画面）、`living-and-rattle.md`（育つ設計手帖・証明・誠実な報告）、`gotchas.md`（落とし穴集） |
| `trustle-init` | 導入後の初期設定を対話で進める。現状の診断 → 対話 → `--dry-run` で変更内容を見せて承諾 → 実行と確認。人の承諾なしに設定ファイルを書き換えない | `cli-hooks-guide.md`（Claude / Codex / agy / Grok と Git の hooks）、`mcp-and-rattle-setup.md`（育つ設計手帖の登録・MCP 登録・VPS の Rattle 接続） |

```sh
trustle skill install                 # 両方のスキルをフォルダごと配置する
trustle skill uninstall               # 配置したファイルと、空になったフォルダを消す
trustle skill print --skill trustle-init --file references/cli-hooks-guide.md
```

配置先は `skill install --help` で確認できます。手で書き換えたファイルがあるスキルは、`--force` を付けない限りスキルごと上書きも削除もしません（古い `SKILL.md` に新しい `references/` だけが混ざるのを防ぐため）。過去の版の `SKILL.md` がそのまま残っている場合は、`--force` なしで最新に更新します。スキルのフォルダやファイルがシンボリックリンクの場合は、リンク先を書き換えないよう、何も変更せずに終了コード 2 で終わります（`~/.claude/skills` 自体が共有フォルダへのリンクである場合は、そのまま使えます）。書き込みは一時ファイルからの置き換えで行い、途中で失敗したときは今回の変更を元に戻します。`skill print` は既定で `trustle` の `SKILL.md` を出力します。

## 育つ設計手帖

`trustle living init` でリポジトリ内の設計を登録し、`trustle living build` で検査を通った版を `.trustle-living/index.html` にまとめます。コメントだけでは版は上がりません。抜け道や構文エラーは保留し、注意と探索打ち切りには印を付けます。`living note <slug> "理由"` で最新版に追記し、`living remove <slug>` で履歴を残して一覧から外せます。

`trustle living serve` は [読み取り専用の手帖](http://127.0.0.1:3457/) を監視・配信します。Tailscale Serve 経由では `--allow-host <端末名>.<tailnet>.ts.net` を追加します。監視だけなら `living watch`、更新漏れの確認には `living status --check` を使います。単体 HTML は生成時点の記録です。最新の Rattle 証明は配信時と status で設計と照合します。MCP でも `living_status`、`living_build`、`living_url` が使えます。

自動更新は `trustle hooks status` と `trustle hooks install --cli all --dry-run` で確認し、本人の了承後に `--dry-run` を外します。対象は `claude|codex|agy|grok|all`、Git の pre-commit だけなら `--git` です。Codex の承認は本人が行います。`trustle hooks uninstall` で解除できます。hook は証明や git add を実行しません。

## 案を図で見比べる

「いまの設計」と各案を押すと、図・守る約束・操作のお試しが切り替わります。青は追加と変更、薄い破線は削除です。「この案を採用して反映」を押すまで設計は変わりません。監視中のファイルには採用時に保存します。共有リンクと WASM 単体版ではブラウザ内に反映し、「図を編集」からファイルを持ち帰れます。

```sh
trustle suggest examples/login-lock-buggy.trustle --json
trustle serve design.trustle --watch --options options.json
```

- `suggest` は約束に違反する直前の操作を外す案、初期状態へ戻す案を再検査し、エラーが減る案を最大2件返します。AI の案がなければ画面にも自動で出ます。
- `--options` の JSON と `POST /api/options`、MCP の `present_options` は共通で、質問 `question` と1〜4件の `options` を渡します。各案に一意の `id`、`title`、変更後の全文 `source`（256 KiB 以内）が必要です。`label`、`recommended`、`reason`、文字列の配列 `pros` と `cons` も指定できます。比較元の全文 `base_source` を添えると、ファイルとの食い違いを検出できます。
- `present_options` の `data.preview_url` を人に渡し、`get_selection` で `data.selected` が真になったら `option_id` と `source` を取得します。ファイルを指定しない MCP では結果はプロセス内だけに残ります。新しい提案の登録や `DELETE /api/options` で選択結果を消せます。

## 検査と証明の範囲

- 状態と変数の組み合わせを幅優先で調べます。変数の更新は同時です。同じ操作に複数の行き先がある場合、全探索ではすべてを調べます。手動操作では `enabled` の `transition` を使って `@番号` でも選べます。
- `reachable` は一度でも条件を満たすかを調べます。例題の `can_recover` はログイン状態への到達だけを表します。ロック解除後に限定して調べるには、ロックされた履歴を変数で持たせます。
- `export --target lean` の定理は `sorry` を含むひな形です。`--target rattle` は [Rattle の契約](https://github.com/anthropics/rattle/blob/main/rattle/docs/GUIDE.md) と AnTT の仕様、自動証明用の `proofs/Lib.antt` を生成します。生成だけでは未証明です。
- `prove` の既定は `fake` で、設計の探索だけを行います。Lean や単体の `rattle build` でひな形を処理しても `proved` は `false` です。

### 本家 Rattle で証明する

SSH 先の `/opt/trustle-rattle` に Docker Compose の `docker-compose.yml` と、ビルド済みの `rattle-prebuilt` サービスを用意します。生成したコードと仕様が送られるため、信頼できる接続先を指定してください。

```sh
export TRUSTLE_SSH_HOST=user@your-host
trustle doctor --json
trustle prove examples/login-lock.trustle --target rattle --worker ssh --json
```

Compose の場所は `TRUSTLE_RATTLE_COMPOSE_DIR`（絶対パス）、証明の制限時間は `TRUSTLE_RATTLE_TIMEOUT_SECS`（既定 180 秒、1〜1800 秒）で変更できます。`local` と `docker`（`TRUSTLE_DOCKER_IMAGE`）でも、実行先の `/opt/rattle/rattle` に本家のソースと Bazel の実行環境があれば証明できます。

`PROVED` は生成した各関数の契約・範囲・不変条件が証明できたことを示します。`reachable` の証明や本番アプリの動作は対象外です。`PROOF_FAILED`（E301）なら関数と証明できなかった条件を、`WORKER_ERROR` なら実行環境を確認してください。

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

- **AI ファーストの全操作面**：CLI（JSON 出力＋修正ヒント付きエラー）・HTTP API・MCP（学ぶ / 組み立てる / 確かめる / 試す）・同梱スキル（`trustle` / `trustle-init`）をすべて AI が扱いやすい形に統一。
- **1 本の実行ファイルに集約**：Rust 単一バイナリの中に、設計チェッカー・変換器・HTTP API・MCP・ブラウザ確認画面（TypeScript を埋め込み）をすべて入れる。
- **Rattle はワーカー分離**：普段の抜け道チェックと確認画面は Rust（Mac / Linux / ブラウザ）で即座に動き、本物の Rattle（x86-64 Linux 専用）による証明が必要なときだけ別ワーカー（Linux / Docker / VPS）へ逃がす。
