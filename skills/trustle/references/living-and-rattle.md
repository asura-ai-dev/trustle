# 育つ設計手帖と、本家 Rattle での証明、誠実な報告

設計を確定させた後に読む。育つ設計手帖（`trustle living`）で版を残し、必要なら本家 Rattle で証明し、結果を正直に人へ伝える。

## 目次

1. 育つ設計手帖とは
2. ふだんの運用（終わる前の確認）
3. 一覧の読み方（`check`・`working`・`proof`）
4. 人に見せる（`living serve`）
5. 本家 Rattle で証明する
6. 証明結果の読み方（`PROVED`・`PROOF_FAILED`・`WORKER_ERROR`）
7. 誠実な報告
8. してはいけないこと

## 1. 育つ設計手帖とは

リポジトリの中の `.trustle` を登録し、検査を通った版だけを `.trustle-living/index.html` に積み上げていく 1 枚のページ。版の履歴、前の版との差分、Rattle 証明の印がまとまる。

- 台帳は `.trustle-living/ledger.json`。無いリポジトリでは `living` の各コマンドは「台帳がありません」（`CONFIG`、終了コード 2）で終わる。
- 終了コード 2 は未登録だけではない。台帳が壊れているとき（JSON として読めない、「台帳の形式が違います」「台帳の識別子が不正です」など）も同じ `CONFIG` で終了コード 2 になる。`summary_ja` を読んで区別する。壊れているときは登録し直さず、人に伝える。
- `.trustle-living/.gitignore` が `index.html`・`hook.log`・`.lock`・`.stage-*` を Git から外している。Git に載るのは台帳と版ごとの控えで、ページは `living build` や `living serve` がその場で作り直す。
- 最初の登録（`trustle living init`）と hooks の導入は `trustle-init` スキルの仕事。人の承諾が要るので、ここでは勝手に実行しない。
- 登録の既定の対象は `**/*.trustle`（`.trustle-living/`・`target/`・`node_modules/` は除く）。

## 2. ふだんの運用（終わる前の確認）

作業を終える前に、必ず次の順で確かめる。

```sh
trustle living status --check --json   # 0 = 遅れなし / 1 = 遅れあり / 2 = 未登録か台帳の破損
trustle living build --json            # 1 のときだけ。検査を通った版を載せる
```

- `living build [<path>...] [--note "理由"]`：対象を絞るならパスを渡す。`--note` はその版に残す一言。
- `living note <slug> "理由"`：最新の版に後から理由を書き足す。
- `living remove <slug>`：履歴を残したまま一覧から外す。ファイルは消えない。
- MCP では `living_status`（確認）、`living_build`（反映。引数は `paths` と `note`）、`living_url`（URL。引数は `slug`）。HTTP の MCP が読み取り専用のときは `living_build` は実行できない。
- コメントだけの変更では版は上がらない（設計の中身が同じため）。
- hooks を入れてあれば、`.trustle` を書き換えるたびに自動で更新される。それでも終わる前の `status --check` は省かない。hooks は「早く新しくする」ためのもので、効かない場面がある。

## 3. 一覧の読み方

`living status --json` の `data.designs[]` を読む。

| フィールド | 値 | 意味 |
|---|---|---|
| `version` | 数 | 載っている最新の版。0 はまだ 1 つも載っていない |
| `check` | `passed` / `warning` / `incomplete` | 載っている版の検査結果。`warning` と `incomplete` は印つきで載る |
| `working` | `clean` | 手元のファイルと載っている版が一致 |
| | `draft_errors` | 手元に抜け道などのエラーがあるので載せていない。正本は前の版のまま |
| | `draft_syntax` | 手元が構文エラーで読めないので載せていない。正本は前の版のまま |
| | `pending` | 自動更新が時間内に確かめきれなかった。次の `living build` で仕上がる |
| | `missing` | 登録したファイルが見つからない |
| `proof` | `none` | 証明の記録なし |
| | `simulated` | 模擬実行やひな形の処理だけ。証明ではない |
| | `proved` | 本家 Rattle で証明済みで、今の設計と一致している |
| | `stale` | 証明した後に設計が変わった。要再証明 |
| | `failed` | 最後の証明が通らなかった |

- `data.messages` は今回変わったことの日本語（「D1 を v2 に更新」「D1 は要再証明」など）。
- `data.outdated` が `true` なら遅れがある。`--check` はこのとき終了コード 1 になる。
- `data.hook.last_error` に、自動更新の最後の失敗が入る。
- 抜け道のある設計は載らない。注意のある設計は印つきで載る。これは決めごとなので変えない。
- `living build` は、`draft_errors` か `draft_syntax` の設計が 1 つでも残っていると `status` が `failed`、終了コード 1 になる（載せられる設計は載る）。

## 4. 人に見せる（`living serve`）

```sh
trustle living serve                 # http://127.0.0.1:3457/ （読み取り専用）
trustle living serve --host <この端末の Tailscale の IP>
trustle living serve --allow-host <端末名>.<tailnet>.ts.net   # tailscale serve 経由
```

- 既定は `127.0.0.1:3457`。確認画面（`trustle serve`、既定 3456）とは別のポート。
- `--port` で番号を変えられる。`--port 0` は空いている番号を自動で選ぶ。ほかのプロセスは止めない。
- 読み取り専用で、配信中はファイルの変更を監視して自動で更新する。監視だけなら `trustle living watch`。
- `tailscale serve` で `https://<端末名>.<tailnet>.ts.net` として見せるときは、その名前を `--allow-host` に渡す（複数指定可。`*.ts.net` と書くと `.ts.net` で終わる名前をすべて許す）。渡さないと 403 になる。
- 設計ごとのページは `<URL>d/<slug>`。`living_url` で取り出せる。
- 人に渡すのは URL と「何が変わったか」の 1 行。`.trustle-living/index.html` を直接開いても同じ内容が見えるが、それは作った時点の記録である。

## 5. 本家 Rattle で証明する

証明は任意の次の一歩。人が図で納得した後に、必要なときだけ進む。

```sh
trustle doctor --json                                                  # 接続先を確かめる
trustle prove <file> --target rattle --worker ssh --json              # 実機で証明する
```

MCP なら `prove_design` に `target: "rattle"`、`worker: "ssh"` を渡す。

- 前提：環境変数 `TRUSTLE_SSH_HOST`（`user@host` の形）が設定され、`trustle doctor --json` の `data.ssh_host_configured` と `data.ssh.available` がどちらも `true` であること。`data.ssh.detail` に `rattle-prebuilt` が出ていれば、接続先に既定の構成が見つかっている。`ssh_host_configured` が `false` のときの `ssh.available` は、手元に `ssh` コマンドがあることしか示さない。整っていなければ `trustle-init` スキルで接続を整える。
- `--worker` の既定は `fake`（設計の探索だけ）。`fake` では `--target` が `lean` でも `rattle` でも `proof_status` は `SIMULATED`、`proved` は `false`。**`--worker` を付け忘れると証明は走らない。**
- `--target` の既定は `lean`。Lean は、実際のワーカー（`local`・`docker`・`ssh`）で動かしてもひな形の処理までで、通っても `proof_status` は `TEMPLATE_CHECKED`、`proved` は `false`。
- 証明の前に `check` のエラーを 0 にする。設計にエラーがあれば、証明が通っても全体は `failed` になる。
- 生成したコードと仕様は接続先に送られる。信頼できる接続先でだけ実行する。
- 制限時間は `TRUSTLE_RATTLE_TIMEOUT_SECS`（既定 180 秒、1〜1800）。Compose の場所は `TRUSTLE_RATTLE_COMPOSE_DIR`（絶対パス、既定 `/opt/trustle-rattle`）。
- `--target rattle` の `prove`（CLI と、標準入出力の MCP の `prove_design`）は、台帳があれば結果を育つ設計手帖に自動で記録する。記録されるのは次の 3 つだけ。
  - `PROVED`（印は `proved`）
  - `PROOF_FAILED`（`E301`。印は `failed`）
  - `fake` の `SIMULATED`（印は `simulated`）
- 記録されないもの：`WORKER_ERROR`（実行できなかっただけなので、前の印がそのまま残る）、実際のワーカーでの `TEMPLATE_CHECKED`、`--target lean` の結果すべて、`trustle serve` の `POST /mcp` 経由の `prove_design`（読み取り専用のとき）。
- 記録は、手元の設計が最新の版と一致している（`working` が `clean`）ときだけ付く。先に `living build` で版を載せておく。設計を変えると印は `stale`（要再証明）に下がる。
- 証明だけ見たいときに、生成物を出すには `trustle export <file> --target rattle -o <dir>`。生成しただけでは未証明。

## 6. 証明結果の読み方

`data.proof_status` と終了コードを読む。`prove` は最初に `check` と同じ検査をして、その結果に証明の結果を重ねる。そのため `status` と終了コードは、もとの検査結果にも左右される。

| `proof_status` | `proved` | `status` | 終了コード | 意味と次の一手 |
|---|---|---|---|---|
| `PROVED` | `true` | 検査結果のまま | 検査が通っていれば 0、抜け道があれば 1 | 生成した各関数の契約・範囲・守る約束が本家 Rattle で証明できた |
| `PROOF_FAILED` | `false` | `failed` | 1 | `diagnostics` に `E301`。`summary_ja` に、通らなかった関数と条件が出る。設計か約束を直す |
| `WORKER_ERROR` | `false` | `worker_error` | 3 | `diagnostics` に `WORKER`。接続・設定・時間切れなど実行環境の問題。設計の良し悪しは分からない |
| `TEMPLATE_CHECKED` | `false` | 検査結果のまま | 検査が通っていれば 0、抜け道があれば 1 | 実際のワーカーでひな形を処理しただけ。証明ではない |
| `SIMULATED` | `false` | 検査結果のまま | 検査が通っていれば 0、抜け道があれば 1 | `fake` の模擬実行（Lean でも Rattle でも）。証明ではない |

- 既定の `fake` はワーカーを使わないので、終了コード 3 にはならない。終了コード 0 は「検査が通った」であって「証明できた」ではない。必ず `proof_status` と `proved` を読む。
- 「検査結果のまま」は、`passed`・`warning`（終了コード 0）、`failed`・`incomplete`（終了コード 1）のどれか。

- `PROOF_FAILED`：`E301` の `summary_ja` にある関数名は `t_<番号>_<操作ID>`（番号は操作を書いた順で 0 始まり）、条件は `inv_<約束ID>`。その操作を、その約束を守る形に直す。詳しい直し方は `references/gotchas.md` と `references/design-and-spec.md` の 7 を読む。直したら `check` → `prove` をやり直す。
- `WORKER_ERROR`：設計を直さない。`trustle doctor --json` で接続先を確かめ、`diagnostics` の `WORKER` の `summary_ja` を読む。「証明に失敗した」とは言わない。「証明を実行できなかった」と言う。
- `data.log`（実行ログの末尾、最大 64 KiB）は、ワーカーのコマンドが実行できたときだけ付く。接続先が未設定、コマンドを起動できない、時間切れ、といった `WORKER_ERROR` では `data.log` が無い。無いことを前提に読む。
- `data.log` は長い。人にはそのまま見せない。

## 7. 誠実な報告

人に結果を伝える前に、返り値の `verified` と `not_verified` を必ず読み、**両方を**日本語で伝える。

`PROVED` のときも、次は証明の対象外であり `not_verified` に残る。必ず伝える。

- `reachable`（達したい目標）は Rattle 側では証明していない。確かめたのは Trustle の全通り検査まで。
- 本番アプリへの組み込みと実行環境。証明したのは設計から生成した関数であって、実際に書かれたアプリのコードではない。

言い方の基準：

| 起きたこと | 言ってよいこと | 言ってはいけないこと |
|---|---|---|
| `check` が `passed` | 「調べた範囲で、約束に反する道は見つかりませんでした」＋未確認の項目 | 「証明済み」「絶対に安全」 |
| `check` が `warning` | 「エラーはありませんが、注意が N 件あります」＋中身 | 「問題なし」 |
| `check` が `incomplete` | 「途中までしか調べられていません」 | 「抜け道なし」 |
| `PROVED` | 「各操作が約束を守ることを本家 Rattle で証明できました」＋対象外の 2 点 | 「アプリが正しく動くことを証明しました」 |
| `PROOF_FAILED` | 「〜の操作で〜の約束が証明できませんでした」 | 「環境のせいです」 |
| `WORKER_ERROR` | 「証明を実行できませんでした（接続・設定の問題）」 | 「証明に失敗しました」「設計に問題があります」 |
| `SIMULATED`・`TEMPLATE_CHECKED` | 「証明はまだ実行していません」 | 「証明済み」 |
| `proof` が `stale` | 「証明した後に設計が変わったので、証明し直す必要があります」 | 「証明済み」 |

報告の形は短く：何を確かめたか（`verified`）、何をまだ確かめていないか（`not_verified`）、次に人が決めること。コードや ID は日本語ラベルに直す。

## 8. してはいけないこと

- `--worker` を付けずに `prove` を実行し、その結果を証明として報告する。
- `WORKER_ERROR` を設計の失敗として扱い、設計を書き換える。
- 証明を通すために約束を消す・弱める。
- `stale` の印が出ているのに「証明済み」と言う。
- 人の承諾なしに `living init` や hooks の導入をする（`trustle-init` スキルに進む）。
- 自分が起動した `living serve` を止めずに終わる。自分が起動していないサーバーを止める。
