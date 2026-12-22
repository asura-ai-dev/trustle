# 育つ設計手帖の登録・MCP 登録・本家 Rattle 接続

hooks 以外の初期設定をするときに読む。どれも `--dry-run` が無いので、実行するコマンドと変わる場所を先に見せ、承諾を取ってから実行する。

## 目次

1. 育つ設計手帖を登録する（`trustle living init`）
2. MCP を登録する
3. doctor の読み方
4. VPS の本家 Rattle につなぐ（`TRUSTLE_SSH_HOST`）
5. 手元だけでできる範囲と限界
6. してはいけないこと

## 1. 育つ設計手帖を登録する

```sh
trustle living init [--title "手帖の名前"] [--include "<パターン>"]... --json
```

- リポジトリ直下に `.trustle-living/` を作り、台帳（`ledger.json`）と 1 枚のページ（`index.html`）、版ごとの控えを置く。設計ファイル（`.trustle`）そのものは書き換えない。
- リポジトリの場所は、今いるフォルダから上へたどって `.git` か `.trustle-living` のある所。見つからなければ今いるフォルダ。
- `--title` を省くと「Trustle 設計手帖」。`--include` を省くと `**/*.trustle`（`.trustle-living/`・`target/`・`node_modules/` は除く）。`--include` は複数回指定できる。
- 登録と同時に検査が走る。エラーのない設計は最初の版（v1）として載る。抜け道などのエラーがある設計は載らず `working` が `draft_errors` に、構文エラーで読めない設計は `working` が `draft_syntax` になる。
- `.trustle-living/.gitignore` も作られ、`index.html`・`hook.log`・`.lock`・`.stage-*` を Git の対象から外す。Git に載るのは台帳と版ごとの控えで、ページ（`index.html`）は既定では載らない。
- **`.trustle-living/` が既にあり、台帳（`ledger.json`）が無い場合**、`living init` はその中の `.gitignore` と `index.html` を新しい内容で上書きする（ほかのファイルは残る）。実行の前に `ls -A .trustle-living` で中身を確かめ、上書きされるものを人に伝える。
- 台帳が既にあるリポジトリでは登録し直しにならず、今の台帳のまま更新だけが走る。

承諾を取る前に見せること：

1. 作られるフォルダの場所（`<リポジトリ>/.trustle-living/`）。
2. 登録される `.trustle` ファイルの一覧（自分でリポジトリ内を探して数と名前を示す）。0 件なら、登録しても空の手帖になるので、先に設計を作るかどうかを聞く。
3. `.trustle-living/` が既にあるか。あれば中身と、上書きされるファイル（`.gitignore`・`index.html`）。
4. `.trustle-living/` を Git に載せるかどうかは人が決めること。既定では台帳と版の控えが載り、`index.html` などは `.trustle-living/.gitignore` で外れる。フォルダごと載せたくなければリポジトリの `.gitignore` に足すが、それも人の承諾を取ってから。

実行後の確認：

```sh
trustle living status --check --json   # 0 = 遅れなし / 1 = 遅れあり / 2 = 未登録か台帳の破損
trustle living serve                   # http://127.0.0.1:3457/ を人に渡す
```

終了コード 2 のときは `summary_ja` を読む。「台帳がありません」なら未登録。JSON の読み取りエラー・「台帳の形式が違います」・「台帳の識別子が不正です」などは台帳の破損なので、登録し直さずに人へ伝える。

`living serve` は動かし続けるコマンド。URL を渡した後、人が見終わったら自分で止める。ポートが使われていたら `--port` で避け、ほかのプロセスは止めない。

## 2. MCP を登録する

MCP を登録すると、AI は Trustle をコマンドではなくツールとして呼べる（`check_design` など 13 個）。登録しなくても CLI で同じことができるので、必須ではない。

Trustle の MCP サーバーは次のコマンドで、標準入出力で話す。

```sh
trustle mcp                    # 設計は呼び出しのたびに source で渡す
trustle mcp --file <設計ファイル>   # そのファイルを既定の設計にする
```

登録コマンド（各 CLI の `mcp add` に、名前 `trustle`、コマンド `trustle`、引数 `mcp` を渡す）：

```sh
claude mcp add trustle -- trustle mcp
codex  mcp add trustle -- trustle mcp
agy    mcp add trustle -- trustle mcp
grok   mcp add trustle -- trustle mcp
```

- 書式は CLI の版で変わりうる。実行の前に、その CLI の `mcp add --help` で確かめる。
- `trustle` に PATH が通っていない環境では、`trustle` の代わりに絶対パス（既定の配置先は `~/.local/bin/trustle`）を書く。インストーラーは最後に、絶対パス入りの Claude Code 用の 1 行を表示する。
- `--file` を付けて登録すると、その 1 つのファイルに固定される。リポジトリをまたいで使う登録では付けない。
- 登録は各 CLI の MCP 設定を書き換える。実行するコマンドと、どの CLI の設定が変わるかを見せて、承諾を取ってから実行する。
- 本家 Rattle の証明を MCP（`prove_design`）から使うなら、MCP サーバーのプロセスに `TRUSTLE_SSH_HOST` が渡る必要がある。渡し方は各 CLI の `mcp add --help` にある環境変数の指定を使う。

登録後の確認：

- その CLI の `mcp list` に `trustle` が出ること。
- CLI を開き直し、ツール一覧に `get_spec`・`check_design` などが出ること。開き直しは人に頼む。
- 外すときは、その CLI の `mcp remove`。これも承諾を取ってから。

使えるツール（13 個）：`get_spec`、`get_example`、`check_design`、`simulate_design`、`explain_design`、`export_formal`、`prove_design`、`preview_url`、`present_options`、`get_selection`、`living_status`、`living_build`、`living_url`。

`trustle serve` を動かしているときは、同じサーバーの `POST /mcp` でも同じツールを呼べる。

ツールのほかに、読むだけのリソースが 4 件ある（`resources/list` で一覧、`resources/read` で中身）。

| URI | 中身 |
|---|---|
| `trustle://spec` | 設計の書き方（`get_spec` の本文と同じ） |
| `trustle://examples/login-lock` | 例題（直した版）の全文 |
| `trustle://examples/login-lock-buggy` | 例題（抜け道のある版）の全文 |
| `trustle://living/ledger` | 育つ設計手帖の台帳（JSON）。未登録のリポジトリでは `null` |

## 3. doctor の読み方

```sh
trustle doctor --json
```

読むだけのコマンド。設定は変えない。`data` の中身：

| フィールド | 意味 |
|---|---|
| `os` / `arch` | この端末の種類 |
| `fake` | 常に `true`。模擬実行はいつでも使える |
| `ssh_host_configured` | `TRUSTLE_SSH_HOST` が設定されているか |
| `ssh.available` / `ssh.detail` | 設定されていれば、接続先で証明の環境が見つかったか。未設定のときは、手元に `ssh` コマンドがあるかどうかだけ |
| `docker.available` | 手元で Docker が動いているか |
| `docker_image_configured` | `TRUSTLE_DOCKER_IMAGE` が設定されているか |
| `lean.available` / `rattle.available` | 手元に `lean`・本家 Rattle の環境があるか |

人への伝え方：

- `ssh_host_configured` が `false`：「証明用のサーバーはまだ設定されていません。設計の検査と確認画面はこのまま使えます」。
- `ssh_host_configured` が `true` で `ssh.available` が `false`：「サーバーは設定されていますが、つながらないか、証明の環境が見つかりません」。`ssh.detail` を読んで原因を絞る。
- 両方 `true` で `ssh.detail` に `rattle-prebuilt` がある：「サーバーで本家 Rattle の証明を実行できる状態です」。

## 4. VPS の本家 Rattle につなぐ

本家 Rattle は x86-64 の Linux でだけ動く。Mac などでは、Linux のサーバー（VPS）に SSH でつないで証明を実行する。

接続先に必要なもの（人、またはサーバーの管理者が用意する）：

- 既定では `/opt/trustle-rattle` に Docker Compose の `docker-compose.yml` があり、ビルド済みの `rattle-prebuilt` サービスが使えること。
- 場所が違う場合は、環境変数 `TRUSTLE_RATTLE_COMPOSE_DIR` に絶対パスを指定する。
- パスワードの入力なしで SSH 接続できること。Trustle は対話なし（鍵での接続）・接続の待ち時間 5 秒でつなぐ。パスワードを聞かれる設定では失敗する。

手順：

1. 接続先（`user@host` の形）を人に聞く。推測しない。
2. まず一時的に指定して、接続だけを確かめる。この段階ではファイルを書き換えない。

   ```sh
   TRUSTLE_SSH_HOST=user@host trustle doctor --json
   ```

3. `data.ssh_host_configured` と `data.ssh.available` が `true` になることを確かめる。ならなければ `data.ssh.detail` を人に伝え、サーバー側の準備を確かめてもらう。
4. つながったら、実際に 1 回証明してみる。**設計から生成したコードと仕様が接続先に送られる**ので、信頼できるサーバーであることを人に確かめてから実行する。

   ```sh
   TRUSTLE_SSH_HOST=user@host trustle prove <設計ファイル> --target rattle --worker ssh --json
   ```

   `data.proof_status` が `PROVED` なら接続は完成。`WORKER_ERROR`（終了コード 3）なら環境の問題、`PROOF_FAILED`（終了コード 1）なら接続はできていて設計の側に直す所がある。
   `WORKER_ERROR` の原因は `diagnostics` の `WORKER` の `summary_ja` を読む。`data.log` は、接続先でコマンドが実行できたときだけ付く（未設定・起動失敗・時間切れでは付かない）。

5. 毎回指定しなくて済むよう、シェルの設定に `export TRUSTLE_SSH_HOST=user@host` を足すかどうかを人に聞く。足すなら、どのファイルに何の 1 行を足すかを見せ、承諾を取ってから。人が自分で足すと言えば任せる。

知っておくこと：

- `TRUSTLE_SSH_HOST` に使える文字は、英数字と `_ - . / : @`。それ以外を含む値や `-` で始まる値は、未設定として扱われる。
- 証明の制限時間は `TRUSTLE_RATTLE_TIMEOUT_SECS`（既定 180 秒、1〜1800）。初回は時間がかかることがある。時間切れは `WORKER_ERROR` になる。
- `doctor` の接続確認は数秒で切り上げる。遅い回線では、つながるのに `available` が `false` になることがある。そのときは 4 の証明で確かめる。
- SSH 以外の実行先：`--worker local`（その端末の `/opt/rattle/rattle` に本家のソースと Bazel がある場合）、`--worker docker`（`TRUSTLE_DOCKER_IMAGE` にイメージ名を指定。x86-64 Linux 用として実行される）。

## 5. 手元だけでできる範囲と限界

サーバーが無くても、Trustle の中心の使い方はすべてできる。

| できること（手元だけ） | コマンド |
|---|---|
| 設計を全通り調べ、抜け道の手順を出す | `trustle check` |
| 操作を順に試す | `trustle simulate` |
| 日本語に訳す | `trustle explain` |
| 図と操作のお試し画面を見せる、案を見比べてもらう | `trustle serve` |
| 自動の修正案 | `trustle suggest` |
| 育つ設計手帖で版を残す | `trustle living` |
| Lean / Rattle 用のひな形を生成する | `trustle export` |

| できないこと（サーバーなどが要る） | 理由 |
|---|---|
| 本家 Rattle での証明（`PROVED`） | 本家 Rattle が x86-64 の Linux 専用のため |

- 手元の `trustle prove`（既定の `--worker fake`）は模擬実行で、設計の検査をもう一度するだけ。`--target` が `lean` でも `rattle` でも `proof_status` は `SIMULATED`、`proved` は `false` のまま。終了コードは検査の結果で決まる（通れば 0、抜け道があれば 1）。
- `trustle export` で生成したものは、証明されていないひな形。
- 人には「設計の抜け道の検査と図での確認は、このままで使えます。数学的な証明まで進めたくなったときに、サーバーを用意します」と伝える。証明が無いことを、検査が弱いことと混同させない。逆に、検査を証明と言い換えない。

## 6. してはいけないこと

- 承諾の前に `living init`、MCP の登録・解除、シェル設定の書き換えを実行する。
- 接続先を推測する。人の知らないサーバーに設計を送る。
- 接続先や鍵の場所を、リポジトリのファイルや報告に書き残す。
- サーバー側の設定（Docker・Compose）を、頼まれていないのに変える。
- `WORKER_ERROR` のまま「証明の準備ができました」と言う。
- 手元の模擬実行（`fake`）を、証明として案内する。
