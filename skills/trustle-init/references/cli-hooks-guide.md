# hooks の導入・確認・解除（CLI ごとの手引き）

hooks を入れる・外す・状態を読むときに読む。hooks は「AI が `.trustle` を書き換えたら、育つ設計手帖を自動で更新する」ための仕組みで、各 CLI の設定ファイルに 1 行のコマンドを足す。

## 目次

1. hooks がすること・しないこと
2. コマンドとフラグ
3. 状態の読み方（`hooks status`）
4. CLI ごとの設定ファイルと注意点
5. Codex：初回の承認と「末尾に足す」理由
6. Git の `pre-commit`
7. 導入の手順（`--dry-run` → 承諾 → 実行 → 確認）
8. 元に戻す（`hooks uninstall`）
9. 失敗したとき
10. してはいけないこと

## 1. hooks がすること・しないこと

足されるコマンドは次の 1 行（`<名前>` は CLI 名、`<代わり>` は `trustle` が無いときに走るコマンド）。

```text
: trustle-living-hook=1; command -v trustle >/dev/null 2>&1 && trustle living hook --cli <名前> || <代わり>
```

| CLI | `<代わり>` |
|---|---|
| Claude Code / Codex / Grok / Git | `true` |
| agy（道具の後 `PostToolUse`） | `printf '{}'` |
| agy（手番の終わり `Stop`） | `printf '{"decision":""}'` |

- 先頭の `: trustle-living-hook=1;` が Trustle の目印。この目印の付いた項目だけを Trustle が足し、外す。
- `trustle` が見つからなければ、`<代わり>` だけが走る。agy は hook の出力を必ず読むので、空の JSON を返す形にしてある。
- **する**：設計の検査、版上げ、ページの作り直し、証明の印を「要再証明」に下げること。
- **しない**：証明の実行、`git add` などの Git への書き込み、AI の作業を止めること。失敗しても終了コードは 0。
- 出力（`trustle living hook` が標準出力に書くもの）：

  | 呼び出し元 | 状態が変わったとき・時間切れのとき | 何も変わらなかったとき |
  |---|---|---|
  | Claude Code / Codex / Grok の `PostToolUse` | `{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"Trustle: …"}}` の 1 行 | 何も出さない |
  | Claude Code / Codex / Grok の `Stop` | 何も出さない | 何も出さない |
  | agy | 常に `{}`（道具の後）か `{"decision":""}`（手番の終わり）。変化の知らせは出ない | 同じ |
  | Git の `pre-commit` | `Trustle: …` の 1 行 | 何も出さない |

  `Trustle: …` の中身は「D1 を v2 に更新」などの日本語。失敗の内容は出力せず、`.trustle-living/hook.log` に残る。
- 1 秒以内に切り上げる。確かめきれなかった分は、次の `trustle living build` か `trustle living serve` の監視が仕上げる。
- 育つ設計手帖の台帳が無いリポジトリでは、何もせずに終わる。全リポジトリ共通の設定に入れても害はない。
- 発火するのは、ファイルを編集する道具の後（`PostToolUse`）と、AI の手番の終わり（`Stop`）。

## 2. コマンドとフラグ

```sh
trustle hooks status    [--cli <名前>] [--git] [--scope user|project] --json
trustle hooks install   [--cli <名前>] [--git] [--scope user|project] [--dry-run] --json
trustle hooks uninstall [--cli <名前>] [--git] [--scope user|project] [--dry-run] --json
```

| フラグ | 値 | 意味 |
|---|---|---|
| `--cli` | `claude` / `codex` / `agy` / `grok` / `all` / `git` | 対象。省くと `all`（4 つの CLI。Git は含まない）。`--target` でも同じ |
| `--git` | — | Git の `pre-commit` も対象にする。`--cli` を省いて `--git` だけなら Git だけ。CLI と両方なら `--cli all --git` |
| `--scope` | `user`（既定）/ `project` | `user` はホームの設定、`project` はリポジトリ内の設定。Git の `pre-commit` には影響しない |
| `--dry-run` | — | 書き換えずに、何がどう変わるかだけを返す |

- **`--cli all` は、入っていない CLI の設定ファイルも作る。** 入っている CLI を確かめ、`--cli` で 1 つずつ指定するのを基本にする。
- `--scope project` では Codex は対象外（返り値に `"skipped": true`）。Codex は `--scope user` でだけ入れられる。
- 何度実行しても結果は同じ。すでに入っていれば `changed` は `false`。
- **`status` も同じ絞り込みで動く。** 引数なしの `trustle hooks status` が返すのは、user 範囲の 4 つの CLI だけ。リポジトリ内の設定は `--scope project`、Git の `pre-commit` は `--git` を付けないと出てこない。「引数なしの `status` に出ない＝入っていない」ではない。

  ```sh
  trustle hooks status --json                              # user 範囲の 4 つの CLI
  trustle hooks status --scope project --json              # リポジトリ内の設定（Codex は skipped）
  trustle hooks status --git --json                        # Git の pre-commit だけ
  trustle hooks status --cli all --git --scope project --json   # リポジトリ内の設定と Git
  ```

## 3. 状態の読み方（`hooks status`）

`data.targets[]` の 1 件が 1 つの対象。

| フィールド | 意味 |
|---|---|
| `cli` | 対象の名前 |
| `file` | 設定ファイルの場所 |
| `installed` | Trustle の hooks が揃って入っているか（CLI は `PostToolUse` と `Stop` の 2 つ、Git は `pre-commit` の 1 つ） |
| `events` | 入っているイベントの名前 |
| `changed` | この実行で変わる（変わった）か |
| `last_run` | **今いるリポジトリで**、その CLI の hook が手帖を更新した（または失敗した）最後の時刻。`null` は記録が無いだけで、走っていないとは限らない |
| `needs_review` | Codex だけ。`true` なら、人の承認がまだ |
| `hint_for_ai` | 次にすることの手がかり（あるときだけ） |
| `action` / `entries` | `--dry-run` のときだけ。`install` か `uninstall` と、足される中身 |

`data.changed` は全体で変更があるか、`data.dry_run` は `--dry-run` だったか。

`last_run` の読み方（`null` を「動いていない」と決めつけない）：

- 記録されるのは、hook が育つ設計手帖を実際に書き換えた回と、失敗した回だけ。hook が走っても、設計に変更がなければ記録は増えず、`null` のまま。
- 記録の置き場は今いるリポジトリの `.trustle-living/hook.log`（直近 200 行）。台帳の無いリポジトリでは常に `null`。別のリポジトリで動いた分は見えない。
- 動いているかを確かめるには、登録済みの `.trustle` を実際に 1 か所書き換えた後で `last_run` と `trustle living status --json` の版を見る。`installed` が `true` で、書き換えた後も `null` のままなら、4 の注意点と 5 を確かめる。

## 4. CLI ごとの設定ファイルと注意点

| CLI | `--scope user` | `--scope project` | 足し方 |
|---|---|---|---|
| Claude Code | `~/.claude/settings.json` | `.claude/settings.json` | `hooks.PostToolUse` の末尾（対象の道具は `Edit\|Write\|MultiEdit`）と `hooks.Stop` の末尾に 1 件ずつ |
| Codex | `~/.codex/hooks.json` | 対象外 | `hooks.PostToolUse` と `hooks.Stop` の末尾に 1 件ずつ（道具の絞り込みなし） |
| agy | `~/.gemini/config/hooks.json` | `.agents/hooks.json` | 一番上に `trustle-living` という名前のかたまりを 1 つ足す |
| Grok | `~/.grok/hooks/trustle-living.json` | `.grok/hooks/trustle-living.json` | Trustle 専用の新しいファイルを作る（対象の道具は `Edit\|Write`） |

共通の安全策：

- 既存の項目は読まない・並べ替えない・消さない。知らないキーと順番はそのまま残す。
- 設定ファイルが JSON として読めなければ、何も書かずに `CONFIG`（終了コード 2）で終わる。
- 全対象の変更を先に組み立ててから書く。1 つでも組み立てに失敗すれば、どのファイルも書き換えない。
- 書き込みは対象を 1 つずつ順に行う（Claude → Codex → agy → Grok → Git）。**途中の対象で書き込みに失敗すると、それより前の対象は書き換わったまま残る。** 複数の対象を一度に指定して失敗したら、`status` で対象ごとの `installed` を確かめ、どこまで入ったかを人に伝える。
- 初めて書き換えるときだけ、隣に `<ファイル名>.trustle-bak` を 1 つ残す（もとのファイルがあった場合）。
- 設定ファイルがシンボリックリンクなら、リンク先の実体を書き換える。共有の設定置き場にリンクしている場合は、そこが変わることを人に伝える。
- どの hooks も `timeout` は 5 秒。

CLI ごとの注意点（2026-12-22 時点の確認）：

- **Claude Code**：特別な手順は無い。
- **Codex**：入れただけでは動かない。5 を読む。
- **agy**：hook の出力を厳密に読むので、Trustle は agy 用に決まった形だけを返す（道具の後は `{}`、手番の終わりは `{"decision":""}`）。`trustle` が見つからないときも、代わりのコマンド（`printf`）が同じ形を返す。状態が変わったことの通知は agy には出ない。設定の形もほかと違い、道具の後は対象の道具を `*`（すべて）にしたかたまり、手番の終わりはコマンド 1 件をそのまま置く。hook は AI の流れを止めて同期で走るが、1 秒以内に終わる。
- **Grok**：Claude 用と Codex 用の hooks も既定で読む。そのため同じ編集で複数回走ることがあるが、2 回目以降は何も書かずに終わるので害はない。リポジトリ内（`--scope project`）の hooks は、Grok でそのフォルダを信頼した後に有効になる。

## 5. Codex：初回の承認と「末尾に足す」理由

- Codex は、新しい hook を人が確認するまで実行しない。`hooks install` の後、**人が Codex を対話で開き、Trustle の hooks（2 件）を承認する**必要がある。
- `hooks status` は `~/.codex/config.toml` の承認の記録を見て、まだなら `needs_review: true` と `hint_for_ai` を返す。そのときは「Codex を開いて、Trustle の hooks を確認してください」と人に頼む。
- **承認を AI が代わりに行わない。** `config.toml` に承認の記録を書き込むのは、人の確認を飛ばすことになる。
- Codex の承認は「設定ファイルの何番目の項目か」に結び付いている。そのため Trustle は必ず**配列の末尾**に足す。先頭や途中に入れると、ほかの hooks の承認がずれる。
- 同じ理由で、外すときに Trustle の項目より後ろに別の項目があると、`hooks uninstall` は「承認位置を保つため変更を中止しました」で止まる（`CONFIG`）。このときは自動では外さない。人に状況を伝え、後ろの項目をどうするか決めてもらう。
- 足すコマンドの文字列は固定で、Trustle を更新しても変わらない。承認し直しは要らない。

## 6. Git の `pre-commit`

```sh
trustle hooks install --git --dry-run --json
```

- commit のときに育つ設計手帖の遅れを直す、最後の受け皿。AI の hooks が効かない場面（人がエディタで直した、hooks 未承認など）を拾う。
- 書き換わるのは、そのリポジトリの `pre-commit`（`core.hooksPath` を設定していればその場所）。Git のリポジトリの中で実行する。
- 既存の `pre-commit` があれば、1 行目（`#!` の行）のすぐ後に、目印つきのかたまりを足す。既存の中身は残る。無ければ `#!/bin/sh` で新しく作り、実行できる権限を付ける。
- シェル以外で書かれた `pre-commit`（1 行目に `sh` を含まない `#!`）には足さず、`CONFIG` で止まる。
- commit は止めない。`git add` もしない。更新したときに 1 行知らせるだけ。更新された `.trustle-living/` を commit に含めるかは人が決める。

## 7. 導入の手順

1. `trustle hooks status --json` で今の状態を読む。リポジトリ内に入れるなら `--scope project`、Git も入れるなら `--git` を付けた `status` も読む。
2. 入れる対象を人と決める（入っている CLI だけ）。
3. 対象ごとに `--dry-run` を実行する：`trustle hooks install --cli claude --dry-run --json`
4. 返り値から、次を日本語で見せる。
   - 書き換わるファイル（`file`）。新しく作られるのか、既存に足すのか。
   - 足される中身（`entries`）。「設計ファイルを編集した後と、AI の手番の終わりに、Trustle の更新コマンドを 1 つ走らせる」。
   - 既存の設定は残ること。バックアップ（`.trustle-bak`）が残ること。`trustle hooks uninstall` で外せること。
5. 人が「はい」と答えたら、同じコマンドから `--dry-run` だけを外して実行する。
6. 入れたときと同じ `--scope`・`--git` を付けた `trustle hooks status --json` で `installed: true` を確かめる。Codex は `needs_review` を見て、承認を頼む。
7. 実際に動くかは、次に登録済みの `.trustle` の中身を変えた後の `last_run` と版で分かる（変更のない回は `last_run` に残らない）。まだ確かめていない段階では「入れました。動作は次の編集で確かめます」と伝える。

## 8. 元に戻す（`hooks uninstall`）

```sh
trustle hooks uninstall --cli claude --dry-run --json   # まず中身を見せる
trustle hooks uninstall --cli claude --json             # 承諾の後
```

- 外すのは目印の付いた Trustle の項目だけ。ほかの hooks は残る。
- 入れた後にほかの設定が変わっていなければ、バックアップの内容に 1 文字単位で戻す。変わっていれば、Trustle の項目だけを取り除いた内容になる（後から足された設定は残る）。
- 外し終わると `.trustle-bak` は消える。
- Trustle が新しく作ったファイル（Grok の専用ファイル、もとは無かった設定ファイルや `pre-commit`）は、中身が空になればファイルごと消える。
- 解除も設定ファイルの書き換えなので、導入と同じく `--dry-run` で見せて承諾を取ってから実行する。
- 外した後は、外したときと同じ `--scope`・`--git` を付けた `trustle hooks status --json` で `installed: false` を確かめる。
- 育つ設計手帖の中身（`.trustle-living/`）は、hooks を外しても残る。

## 9. 失敗したとき

| メッセージ | 意味 | すること |
|---|---|---|
| 設定ファイルの場所と JSON のエラー | 設定ファイルが JSON として読めない | 書き換えていない。場所を人に伝え、直してもらう。自分で直さない |
| 設定が別の操作で更新されました。再実行してください | 書く直前に、ほかの道具がファイルを変えた | 書き換えていない。`--dry-run` からやり直す |
| 承認位置を保つため変更を中止しました | Codex で、Trustle の後ろに別の項目がある | 5 を読む |
| シェル以外の pre-commit には追記できません | `pre-commit` がシェル以外 | Git の hook は諦め、AI の hooks と終了前の確認で補う |
| 既存の Trustle ブロックを確認してください | `pre-commit` の Trustle のかたまりが手で変えられている | 人に見てもらう |
| Git リポジトリ内で実行してください | Git のリポジトリの外で `--git` を使った | リポジトリの中で実行する |
| バックアップがリンクです | `.trustle-bak` がシンボリックリンク | 人に見てもらう |

失敗はすべて `CONFIG`（終了コード 2）。同じコマンドを繰り返さず、メッセージを読んで人に伝える。
上の表のうち「設定が別の操作で更新されました」や書き込み権限のエラーは、書き込みの途中で起きる。複数の対象を指定していた場合、先に書き終えた対象は残っているので、`status` で確かめてから報告する。

## 10. してはいけないこと

- `--dry-run` を見せずに `install` や `uninstall` を実行する。
- 各 CLI の設定ファイルを、エディタや別のコマンドで直接書き換える。
- 入っていない CLI にまで `--cli all` で設定ファイルを作る。
- Codex の承認の記録を自分で書く。
- `.trustle-bak` を消す・書き換える。
- 「入れました」を、`hooks status` で確かめずに言う。
