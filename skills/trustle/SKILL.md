---
name: trustle
description: "非エンジニアの要望を状態遷移と守る条件に落とし込み、Trustle で全通りの抜け道を検査してから、ブラウザの図とお試し画面で意図どおりか確認してもらう。「設計を確かめたい」「抜け道がないか見て」「仕様を図にして」「実装前に矛盾を潰して」「trustle で」で発動。hooks・MCP・Rattle 接続の初期設定は trustle-init スキルを使う。"
---

# Trustle — 設計の抜け道を潰し、図で納得してから作る

人は `.trustle` の書式もコマンドも覚えなくてよい。あなたが書き、直し、ブラウザの確認画面にして渡す。
人が触るのは確認画面だけ。CLI・MCP・HTTP API はすべてあなたが使う。

このファイルは入口だけを書く。細かい書き方と手順は `references/` に分けてあり、下の表の場面になったときだけ読む。

## 使う場面・使わない場面

- 使う：状態の流れや「絶対に起きてはいけないこと」がある設計を、作る前に確かめたいとき。
- 使わない：色や余白だけの調整、計算そのものの実装、すでに確定した仕様の軽い直し。
- 初期設定（hooks・育つ設計手帖の登録・MCP 登録・VPS の Rattle 接続）は `trustle-init` スキルの仕事。ここでは設定ファイルを書き換えない。

## 手段の選び方

1. MCP に `check_design` などのツールがあれば MCP を使う。
2. 無ければ CLI を使う（`trustle check <file> --json` など。`--json` はどのコマンドにも付けられる）。
3. `trustle` コマンドが無ければ、インストール手順を 1 行で案内して止まる。勝手に環境を作り始めない。

| やること | MCP ツール | CLI |
|---|---|---|
| 書き方を読む | `get_spec` / `get_example` | `trustle spec` |
| 抜け道を調べる | `check_design` | `trustle check <file> --json` |
| 操作を順に試す | `simulate_design` | `trustle simulate <file> --events a,b --json` |
| 日本語に訳す | `explain_design` | `trustle explain <file>` |
| 確認画面を渡す | `preview_url` | `trustle serve <file> --watch` |
| 案を見比べてもらう | `present_options` → `get_selection` | `trustle serve <file> --watch --options <json>` |
| 自動の修正案 | （画面に自動で出る） | `trustle suggest <file> --json` |
| Lean / Rattle を出す | `export_formal` | `trustle export <file> --target rattle -o <dir>` |
| 証明する | `prove_design` | `trustle prove <file> --target rattle --worker ssh --json` |
| 育つ設計手帖 | `living_status` / `living_build` / `living_url` | `trustle living status` / `build` / `serve` |

## 基本の流れ

1. **書き方を引く**：`get_spec`（または `trustle spec`）を最初に 1 回読む。文法はここに書かず、実行時の出力を正とする。
2. **設計を書く**：要望から、状態・有界な変数・操作（`on`）・守る約束（`invariant`）・達したい目標（`reachable`）を `.trustle` に書く。ラベルは分かりやすい日本語にする。
3. **抜け道を検査して直す**：`check_design`（`trustle check <file> --json`）を実行する。
   - 構文エラーと明らかな抜け道は、`diagnostics` の `trace` と `hint_for_ai` を読んで自分で直し、エラー 0 になるまで再実行する。
   - 直し方が業務判断で分かれるときは自分で決めない。2〜3 案を作って人に選んでもらう。
4. **日本語訳と確認画面を渡す**：`explain_design`（`trustle explain`）で約束の日本語を確かめ、`trustle serve <file> --watch` の URL を渡す。
5. **納得してから次へ**：人が図とお試し画面で OK を出したら、必要に応じて `export_formal` で仕様を出し、`prove_design` で本家 Rattle の証明に進む。
6. **終わる前**：`trustle living status --check` を実行する。終了コード 1 なら `trustle living build` で育つ設計手帖を更新し、保留と要再証明を確かめる。
   終了コード 2 は `summary_ja` を読む。「台帳がありません」は未登録で、登録は `trustle-init` スキルに任せる。それ以外は台帳の破損なので人に伝える。

## どの場面でどれを読むか

| 場面 | 読むファイル |
|---|---|
| `.trustle` を書く・直す。`note` と `files`、有界変数、日本語ラベル、`check --strict` の読み方、Rattle で通る約束の書き方 | `references/design-and-spec.md` |
| 人に案を選んでもらう。`present_options` と `--options` の JSON、良い案の作り方、案どうしの差分、スマホから見せる `--host`、`get_selection` | `references/options-and-review.md` |
| 育つ設計手帖（`trustle living`）を運用する。本家 Rattle で証明する。結果を報告する | `references/living-and-rattle.md` |
| うまく動かない・結果が腑に落ちない。Codex で発動しない、`check` は通るのに Rattle で落ちる、`incomplete`、ポートが使われている、Tailscale で 403 | `references/gotchas.md` |

人に結果を伝える前には、`references/living-and-rattle.md` の「誠実な報告」を一度読む。

## 終了コードと状態

| 終了コード | 意味 | あなたがすること |
|---|---|---|
| 0 | 成功（`status` は `passed` か `warning`） | `warning` は注意の中身を読んで人に伝える |
| 1 | 設計のエラー、探索の打ち切り（`incomplete`）、証明の失敗 | `diagnostics` を読んで直す。業務判断なら人に聞く |
| 2 | 引数や設定の誤り（`CONFIG`） | 入力・ファイル・ポートを確かめる |
| 3 | 証明の実行環境の問題（`worker_error`） | `trustle doctor --json` で接続先を確かめる |

## 絶対に守ること

- 結果には必ず **確認できたこと（`verified`）** と **まだ確認していないこと（`not_verified`）** の両方を添える。
- `incomplete`（探索の打ち切り）のときは「抜け道なし」「安全」と言わない。
- `proved` が `true` になるのは、本家 Rattle で証明が通ったとき（`proof_status` が `PROVED`）だけ。既定の `fake`（`SIMULATED`）やひな形の処理を「証明済み」と言わない。終了コード 0 だけで判断しない。
- `PROVED` でも、`reachable` の目標と本番アプリの動作は証明の対象外。そのまま伝える。
- 業務判断を勝手に決めない。約束（`invariant`）を弱めたり消したりして検査を通さない。
- 人への説明に `.trustle` の記号、内部 ID、エラーコードを並べない。日本語ラベルで話す。
- 設定ファイル（各 CLI の hooks など）を、人の承諾なしに書き換えない。必要なら `trustle-init` スキルに進む。
- 使用中のポートを空けるために、ほかのプロセスを止めない（`--port` で避ける）。
- このスキルに書いていないフラグや仕様を想像で使わない。迷ったら `trustle <コマンド> --help` を読む。
