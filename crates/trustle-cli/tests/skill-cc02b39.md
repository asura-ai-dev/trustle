---
name: trustle
description: "非エンジニアの要望を状態遷移と守る条件に落とし込み、Trustle で全通りの抜け道を検査してから、ブラウザの図とお試し画面で意図どおりか確認してもらう。「設計を確かめたい」「抜け道がないか見て」「仕様を図にして」「実装前に矛盾を潰して」「trustle で」で発動。"
---

# Trustle — 設計の抜け道を潰し、図で納得してから作る

人は `.trustle` の書式もコマンドも覚えなくてよい。あなたが書き、直し、ブラウザの確認画面にして渡す。

## 使う手段の選び方

1. MCP に `check_design` などがあれば MCP を使う。
2. 無ければ CLI（`trustle check --json` など）を使う。
3. `trustle` コマンド自体が無ければ、インストール手順を 1 行で案内して止まる。

## 育つ設計手帖

- 初回は `trustle living status --json` で台帳を確認し、なければ `trustle living init`。`trustle hooks status --json` で未導入なら、本人の了承後に `trustle hooks install --cli <名前>`。
- 終了前に `trustle living status --check` が 1 なら `trustle living build` で更新し、保留や要再証明を確認する。`trustle living serve` の URL を人に渡す。

## 基本手順

1. **書き方を引く**：最初に `get_spec`（または `trustle spec`）を 1 回読み、最新の構文を確認する。
2. **設計を書く**：人の要望から、状態・変数（有界）・遷移・守る条件（`invariant`）・到達したいゴール（`reachable`）を `.trustle` に書く。状態名と約束のラベルは分かりやすい日本語にする。
   状態名の後に `note "短い補足" files ["src/main.rs", "README.md"]` をこの順で添えると図で確認できる（どちらも任意）。
3. **抜け道を検査して直す**：`check_design`（または `trustle check <file> --json`）を実行する。
   - 構文エラーや明らかな抜け道（`E101`〜`E103`）は、返ってきた反例手順と `hint_for_ai` を見て自分で直し、エラー 0 になるまで再実行する。
   - 業務判断や直し方が分かれるときは、`present_options` に質問と2〜3案（各案の id・タイトル・変更後の全文・おすすめ印・理由・利点・注意点）を渡す。`preview_url` で人に図と操作を比べて採用してもらい、`get_selection` で選んだ `source` を受け取る。必要ならその案を `prove_design` で証明する。
4. **日本語訳と確認画面を渡す**：`explain_design`（または `trustle explain`）で日本語の約束を確認し、`trustle serve --watch <file>`（スマホ等から見る場合は Tailscale の IP を `--host` に指定）でブラウザ画面を開ける URL を渡す。
5. **納得後に次へ進む**：人が図とお試し画面で OK を出したら、必要なら `export_formal`（`trustle export`）で Lean / Rattle 仕様を生成する。

## 守ること

- 結果には必ず **確認できたこと（`verified`）** と **まだ確認していないこと（`not_verified`）** を正直に添える。
- 本家 Rattle で証明するときは、接続先を確認して `prove_design`（`target=rattle`、`worker=ssh`）を使う。`proved: true` でも `reachable` と本番環境の動作は証明の対象外。`E301` は証明できなかった条件、`WORKER` は実行環境を確認する。
- 探索が上限に達した（`incomplete`）ときは「抜け道なし」と言わない。
- 人への説明に `.trustle` の記号や内部 ID を並べず、日本語ラベルで話す。
