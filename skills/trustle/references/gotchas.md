# 落とし穴集

うまく動かないとき、結果が腑に落ちないときに読む。症状から引く。実際に踏んだ穴と、実装の挙動で確かめたものだけを載せている。

## 目次

1. スキルが発動しない（Codex など）
2. `check` は通るのに Rattle で落ちる
3. `incomplete` が返ってきた
4. ポートが使われていて起動できない
5. Tailscale 経由で 403 になる
6. 採用しても設計が変わらない
7. `prove` したのに `proved` が `false`
8. 証明が `WORKER_ERROR` で終わる
9. 育つ設計手帖が「台帳がありません」で止まる
10. hooks を入れたのに更新されない
11. 「外部で更新されました」で登録・保存に失敗する
12. 注意があるのに終了コードが 0

## 1. スキルが発動しない（Codex など）

- 症状：「設計を確かめたい」と頼んでも、このスキルが読み込まれないまま作業が始まる。Codex で起きやすい。
- 対処：人に、スキル名を名指しして頼んでもらう（「trustle スキルを使って」「trustle-init で初期設定して」）。発動語の言い回しに頼らない。
- あなたが別の AI に頼むときも、依頼文の最初にスキル名を書く。
- スキルが置かれていない可能性もある。`trustle skill install --help` で配置先を確かめる。

## 2. `check` は通るのに Rattle で落ちる

- 症状：`check` は `passed` なのに、`prove --target rattle --worker ssh` が `PROOF_FAILED`（`E301`）になる。
- 原因：調べる範囲が違う。`check` は初期状態から実際にたどり着ける組み合わせだけを見る。Rattle は操作 1 つを関数 1 つにして、関数ごとに単独で証明する。前提にできるのは、その操作の出発状態（`from`）にいること、各変数が宣言した範囲に収まっていること、操作の条件（`when`）が成り立つこと、実行前にすべての約束が成り立つこと、の 4 つだけ。たどり着けない組み合わせでも、約束で禁止されていなければ「ありうる入力」として扱われる。関数単体では前提が足りない、という落ち方になる。

説明用の例（`check` が通ること、生成される関数が「全約束を前提に全約束を保証する」形になることまで確認済み）：

```text
model order "注文"
states { cart "カート", shipping "発送待ち", done "完了" }
initial cart
terminal done
var paid: bool = false "支払い済み"
on pay "支払う" from cart -> shipping do paid = true
on finish "発送を完了する" from shipping -> done
invariant paid_when_done "完了しているなら支払い済み": state == done => paid
```

`check` は通る。発送待ちに来る道は「支払う」しかなく、実際には必ず支払い済みだからである。しかし Rattle は「発送を完了する」の関数を単独で見る。「発送待ちで未払い」は約束のうえでは禁止されていないので、そこから完了に進むと約束が破れる、として証明が通らない。

- 読み方：`E301` の `summary_ja` に、通らなかった関数 `t_<番号>_<操作ID>`（番号は操作を書いた順、0 始まり）と、通らなかった条件 `inv_<約束ID>` が出る。前提として並ぶほかの約束ではなく、通らなかった条件だけが報告される。
- 直し方は 2 つ。どちらも「暗黙に成り立っていた前提」を書き出す。
  1. 状態と変数の関係を約束に足す：`invariant paid_when_shipping "発送待ちなら支払い済み": state == shipping => paid`
  2. 操作の条件に前提を書く：`on finish "発送を完了する" from shipping when paid -> done`
- 足した後は必ず `check` をやり直してから `prove` に戻る。足した約束が実際には成り立たなければ、`check` が `E101` で教えてくれる。
- 約束を消して通すのは不可。通らない理由が業務の決めごとに関わるなら、人に聞く。

## 3. `incomplete` が返ってきた

- 症状：`status` が `incomplete`、`ok` が `false`、終了コード 1。`not_verified` に「探索上限で打ち切りました」が入る。
- 意味：調べきれていない。抜け道がないとは言えない。到達できない目標（`E103`）や、到達しない状態・起きない操作（`W201`・`W204`）も判定されていない。
- 対処の順：
  1. 変数の範囲を、意味のある最小まで狭める（回数を 0..1000 で持っていないか）。
  2. それでも足りなければ上限を上げる：`trustle check <file> --max-states <数> --max-depth <数> --json`（MCP は `max_states` が 500000 まで、`max_depth` が 10000 まで）。
  3. 設計を分ける。独立した流れは別の `.trustle` にする。
- 人には「途中までしか調べられていません」と伝える。`incomplete` のまま確認画面を「問題なし」として渡さない。
- 案の比較でも、`incomplete` の案は「解消したかは未確認」と表示され、解消件数は 0 として扱われる。

## 4. ポートが使われていて起動できない

- 症状：`trustle serve` や `trustle living serve` が `CONFIG`（`Address already in use`）、終了コード 2 で終わる。
- 対処：`--port <別の番号>` を付ける。`--port 0` なら空いている番号が自動で選ばれるので、表示された URL を人に渡す。
- **そのポートを使っているプロセスを止めない。** 別の作業の確認画面かもしれない。あなたが起動したと確かめられるものだけを止める。
- 既定は確認画面が 3456、育つ設計手帖が 3457。

## 5. Tailscale 経由で 403 になる

- 症状：スマホなどから開くと 403。
- 原因：どちらのサーバーも、開いたアドレス以外の名前（Host）で来たアクセスを拒否する。
- 確認画面（`trustle serve`）：`--host <この端末の Tailscale の IP>` で起動し、`http://<その IP>:<ポート>/` をそのまま開く。`tailscale serve` の `https://<端末名>.<tailnet>.ts.net` では開けない（許可する名前を足すフラグは無い）。
- 育つ設計手帖（`trustle living serve`）：`tailscale serve` 経由で見せるなら `--allow-host <端末名>.<tailnet>.ts.net` を付ける。読み取り専用なので、こちらだけ名前を足せる。
- `127.0.0.1` で起動したものは、ほかの端末からは開けない。

## 6. 採用しても設計が変わらない

- `--host 0.0.0.0` で起動している：見られるが保存できない。具体的な IP で起動し直す。
- `--watch` を付けていない：採用はブラウザの中だけに反映され、ファイルは変わらない。
- ファイルを指定しない MCP：結果はプロセスの中だけに残る。`get_selection` の `source` を自分でファイルに書く。
- 共有リンクやブラウザ単体版：ブラウザの中だけに反映される。「図を編集」からファイルを持ち帰ってもらう。

## 7. `prove` したのに `proved` が `false`

- `--worker` を付けていない：既定は `fake`。`--target` が `lean` でも `rattle` でも `proof_status` は `SIMULATED`。
- `--target` を付けていない：既定は `lean`。実際のワーカーで動かしても、ひな形の処理までで `TEMPLATE_CHECKED`。
- 実機で証明するには `--target rattle --worker ssh`（または環境の整った `local`・`docker`）の両方が要る。
- 終了コード 0 を「証明できた」と読まない。`SIMULATED` と `TEMPLATE_CHECKED` の終了コードは、もとの検査結果で決まる（通れば 0、抜け道があれば 1）。`fake` で 3 になることはない。
- 育つ設計手帖の印も同じ。`--target rattle` を `fake` で動かすと `simulated` と記録される。`proved` になるのは `PROVED` のときだけ。

## 8. 証明が `WORKER_ERROR` で終わる

- 終了コード 3、`diagnostics` に `WORKER`。設計の問題ではなく、実行環境の問題。設計を直さない。
- `trustle doctor --json` を実行し、`data.ssh_host_configured` と `data.ssh.available` を確かめる。
- 原因は `diagnostics` の `WORKER` の `summary_ja` に出る。`data.log` は、ワーカーのコマンドが実行できたときだけ付く。接続先の未設定・起動の失敗・時間切れでは `data.log` そのものが無い。
- `WORKER_ERROR` は育つ設計手帖に記録されない。前の証明の印（`proved` や `failed`）はそのまま残るので、「今回の結果が反映された」と思い込まない。
- `TRUSTLE_SSH_HOST` に英数字と `_-./:@` 以外の文字があるか、`-` で始まっていると、未設定として扱われる。
- 時間切れなら `TRUSTLE_RATTLE_TIMEOUT_SECS` を上げる（1〜1800 秒）。
- 接続の設定は `trustle-init` スキルの `references/mcp-and-rattle-setup.md` に手順がある。

## 9. 育つ設計手帖が「台帳がありません」で止まる

- `trustle living status` などが `CONFIG`、終了コード 2 で、`summary_ja` が「台帳がありません」。まだ登録していないリポジトリである。
- 同じ終了コード 2 でも、`summary_ja` が JSON の読み取りエラー・「台帳の形式が違います」・「台帳の識別子が不正です」なら、台帳はあるが壊れている。未登録と決めつけて登録し直さない。内容を人に伝える。
- `--check` の終了コード 1（遅れあり）とは別物。2 を「遅れあり」と読み違えない。
- 登録（`trustle living init`）はリポジトリにフォルダを作るので、人に確かめてから。`trustle-init` スキルに進む。

## 10. hooks を入れたのに更新されない

- Codex：入れただけでは動かない。人が Codex を開いて、Trustle の hooks を承認する必要がある。`trustle hooks status --json` の `needs_review` が `true` なら承認待ち。
- `hooks status` の `last_run` が `null`：未発火とは限らない。記録されるのは、hook が手帖を書き換えた回と失敗した回だけで、設計に変更のない回は `null` のまま。台帳の無いリポジトリでも常に `null`。登録済みの `.trustle` の中身を実際に変えてから見る。
- `hooks status` に出てこない：引数なしの `status` は user 範囲の 4 つの CLI だけを返す。リポジトリ内の設定は `--scope project`、Git の `pre-commit` は `--git` を付けて見る。
- 複数の CLI に一度に入れて途中で失敗した：書き込みは対象ごとに順に行うので、先に書き終えた CLI の設定は残っている。`status` で対象ごとに `installed` を確かめる。
- agy：`trustle` が PATH に無いと、代わりのコマンドが空の JSON（`{}` か `{"decision":""}`）を返すだけで、更新は走らない。agy には状態が変わった知らせも出ない。
- 走ったが失敗した：`trustle living status --json` の `data.hook.last_error` を読む。hook は失敗しても AI の作業を止めず、何も表示しない。
- 台帳が無いリポジトリでは、hook は何もせずに終わる。
- 自動更新は 1 秒以内で切り上げる。確かめきれなければ `working` が `pending` になり、次の `living build` で仕上がる。
- hooks が効かなくても、終わる前の `trustle living status --check` と `trustle living build` で追いつける。

## 11. 「外部で更新されました」で登録・保存に失敗する

- 案を作った後に、設計ファイルが別の手で書き換わっている。`base_source` と今のファイルの中身が違う。
- `base_source` にも 256 KiB の上限がある。超えると「設計は 256 KiB までです」の `CONFIG` になる。
- 今のファイルを読み直し、その全文をもとに案を作り直して登録する。古い全文で上書きしない。

## 12. 注意があるのに終了コードが 0

- 注意（`W201`〜`W204`）だけなら `status` は `warning`、`ok` は `true`、終了コードは 0。終了コードだけ見て「問題なし」と判断しない。
- 注意も失敗として扱いたいときは `--strict`（MCP は `strict: true`）。
