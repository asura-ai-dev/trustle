---
name: trustle-init
description: "Trustle を入れた後の初期設定を、対話で安全に進める。現状を診断し、hooks（設計を書き換えたら育つ設計手帖を自動更新）・育つ設計手帖の登録・MCP 登録・VPS の本家 Rattle 接続を、必ず変更内容を見せて承諾を取ってから設定する。「trustle-init」「trustle の初期設定」「trustle のセットアップ」「trustle の hooks を入れて」「trustle を使えるようにして」「trustle の hooks を外して」で発動。設計の検査そのものは trustle スキルを使う。"
---

# trustle-init — Trustle の初期設定を、対話で安全に

Trustle を入れた直後、または新しいリポジトリで使い始めるときの設定係。
設定ファイルを書き換える作業なので、**診断 → 対話 → 変更内容を見せて承諾 → 実行と確認**の 4 ステップを必ず順に進める。

このファイルは入口と手順だけを書く。CLI ごとの細部は `references/` に分けてあり、下の表の場面になったときだけ読む。

## 鉄則

**人の承諾なしに、設定ファイルを 1 つも書き換えない。**
承諾とは、変更されるファイルと変更の中身を見せたうえで、人が「はい」と答えること。前の会話での承諾や、ほかの項目への承諾は使い回さない。

## 設定できること

| 項目 | 何が変わるか | 書き換わる場所 |
|---|---|---|
| 育つ設計手帖の登録 | このリポジトリの `.trustle` を登録し、版の履歴ページを作る | リポジトリ内の `.trustle-living/` |
| hooks | AI が設計を書き換えるたび、育つ設計手帖を自動で更新する | 各 CLI の設定ファイル（Claude / Codex / agy / Grok）、Git の `pre-commit` |
| MCP 登録 | AI が Trustle を MCP のツールとして呼べるようにする | 各 CLI の MCP 設定 |
| 本家 Rattle 接続 | VPS で証明を実行できるようにする | 環境変数 `TRUSTLE_SSH_HOST`（シェルの設定） |

全部を入れる必要はない。人が要ると言ったものだけを設定する。

## ステップ 1：現状を診断する（読むだけ）

設定を始める前に、次を実行して結果を読む。この段階では何も書き換えない。

```sh
trustle --version              # 入っているか、どの版か
trustle doctor --json          # 証明の実行環境（ssh・docker・lean・rattle）
trustle hooks status --json    # user 範囲（ホームの設定）の 4 つの CLI の hooks だけ
trustle living status --json   # 育つ設計手帖の状態（終了コード 2 = 未登録か、台帳の破損）
```

- `trustle` が見つからなければ、インストール手順を 1 行で案内して止まる。
- `hooks status` と `living status` は、設定したいリポジトリの中で実行する。
- 引数なしの `hooks status` が見るのは、user 範囲の 4 つの CLI だけ。リポジトリ内の設定は `--scope project`、Git の `pre-commit` は `--git` を付けて別に確かめる（`--git` だけを付けると Git だけが返る）。
- `living status` の終了コード 2 は、未登録（「台帳がありません」）のほか、台帳が壊れているときにも出る。`summary_ja` を読んで区別する。壊れているときは登録し直さず、内容を人に伝える。
- あわせて、どの AI の CLI が入っているか（`claude`・`codex`・`agy`・`grok`）と、Git のリポジトリかどうか、`.trustle` ファイルがあるかを確かめる。
- 読み方は `references/cli-hooks-guide.md` の「状態の読み方」と `references/mcp-and-rattle-setup.md` の「doctor の読み方」。

## ステップ 2：診断を伝えて、対話で決める

診断の結果を、普通の日本語で短く伝える（入っている CLI、hooks の有無、手帖の有無、証明の環境）。そのうえで、まとめて聞く。小出しに質問を重ねない。

1. どれを設定するか（上の表の 4 項目から）。
2. hooks を入れるなら、どの CLI に入れるか。入っている CLI だけを候補にする。
3. hooks の範囲：この端末の全リポジトリで効かせる（`--scope user`、既定）か、このリポジトリだけ（`--scope project`）か。
4. Git の commit のときにも更新するか（`--git`）。
5. 本家 Rattle の証明を使う予定があるか。あるなら接続先（`user@host`）。

おすすめを 1 つ添える。迷ったら「育つ設計手帖の登録 ＋ 普段使う CLI の hooks」から始め、MCP と Rattle は必要になってからでよい。

## ステップ 3：変更内容を見せて、承諾を取る

実行の前に、**何のファイルがどう変わるか**を必ず見せる。

- hooks：`--dry-run` を付けて実行し、返り値の `data.targets[]` から、書き換わるファイル（`file`）と足される中身（`entries`）を人に見せる。

  ```sh
  trustle hooks install --cli <claude|codex|agy|grok|all> --dry-run --json
  ```

- 育つ設計手帖：`--dry-run` は無い。作られるフォルダ（リポジトリ直下の `.trustle-living/`）と、登録される `.trustle` ファイルの一覧を、自分で調べて見せる。
  `.trustle-living/` が既にあるのに台帳（`ledger.json`）が無いときは、先に中身を確かめる。`living init` はその中の `.gitignore` と `index.html` を上書きするので、消えるものを伝えてから承諾を取る。
- MCP 登録・Rattle 接続：`--dry-run` は無い。実行するコマンドそのものと、書き換わる設定を見せる。

見せ方は、ファイルの場所・足されるもの・既存の設定は残ること・元に戻す方法の 4 点。JSON をそのまま貼らず、要点を日本語にする。
人が「はい」と答えた項目だけを、次のステップで実行する。答えがあいまいなら、もう一度聞く。

## ステップ 4：実行し、動作を確かめ、次の一歩を案内する

1. 承諾を得たコマンドを、`--dry-run` を外して実行する。見せた内容と違うコマンドは実行しない。
2. 確かめる：入れたときと同じ `--scope`・`--git` を付けた `trustle hooks status --json` で `installed` が `true` か、`trustle living status --check --json` が終了コード 0 か、`trustle doctor --json` が期待どおりか。
3. 人の操作が残っていれば伝える。Codex は、人が Codex を開いて hooks を承認するまで動かない（`needs_review` が `true`）。
4. 結果を報告する：変えたファイル、変えなかったもの、確かめられたこと、まだ確かめていないこと。
5. 次の一歩を 1 つだけ案内する：「設計を確かめたいときは、trustle スキルを使ってと話しかけてください」。育つ設計手帖を見るなら `trustle living serve` の URL を渡す。

## どの場面でどれを読むか

| 場面 | 読むファイル |
|---|---|
| hooks を入れる・外す・状態を読む。CLI ごとの設定ファイルと注意点、Codex の承認、Git の `pre-commit`、元に戻す手順 | `references/cli-hooks-guide.md` |
| 育つ設計手帖を登録する。MCP を登録する。`TRUSTLE_SSH_HOST` で VPS の本家 Rattle につなぐ。手元だけでできる範囲を説明する | `references/mcp-and-rattle-setup.md` |

## 絶対に守ること

- 承諾の前に、`--dry-run` なしの `hooks install`・`hooks uninstall`、`living init`、MCP の登録、シェル設定の書き換えを実行しない。
- 各 CLI の設定ファイルを、自分で直接編集しない。必ず `trustle hooks` を通す（既存の設定を壊さず、元に戻せる形で足すため）。
- Codex の承認を、人の代わりに行わない。承認の記録を自分で書き込まない。
- 失敗したら、同じコマンドを繰り返さない。返ってきたメッセージを読み、原因を人に伝える。
- 接続先（`user@host`）や鍵などの秘密を、ファイルや報告に勝手に書き残さない。
- 入れていないものを「入れました」と言わない。`status` で確かめたことだけを報告する。
- このスキルに書いていないフラグを想像で使わない。迷ったら `trustle hooks install --help` などを読む。
