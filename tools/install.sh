#!/bin/sh
set -eu
case "$(uname -s)" in
 Darwin) os=apple-darwin ;;
 Linux) os=unknown-linux-gnu ;;
 *) echo 'macOS または Linux で実行してください' >&2; exit 2 ;;
esac
case "$(uname -m)" in
 arm64|aarch64) cpu=aarch64 ;;
 x86_64|amd64) cpu=x86_64 ;;
 *) echo '未対応の CPU です' >&2; exit 2 ;;
esac
# HOME が空だと、スキルの配置先 ~/.agents がカレントディレクトリになってしまう。
if [ -z "${HOME:-}" ]; then
  echo 'HOME がありません。HOME を設定してからやり直してください' >&2
  exit 2
fi
bin=${TRUSTLE_BIN_DIR:-"$HOME/.local/bin"}
mkdir -p "$bin"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if [ -n "${TRUSTLE_BINARY:-}" ]; then
  cp "$TRUSTLE_BINARY" "$tmp/trustle"
else
  base=${TRUSTLE_RELEASE_URL:-https://github.com/asura-ai-dev/trustle/releases/latest/download}
  curl -fLsS "$base/trustle-$cpu-$os" -o "$tmp/trustle"
fi
install -m 755 "$tmp/trustle" "$bin/trustle"
if "$bin/trustle" skill install; then :; else
  skill_exit=$?
  echo "スキルを配置できませんでした（終了コード ${skill_exit}）。上のエラーを直してから、\"$bin/trustle\" skill install をやり直してください。" >&2
  exit "$skill_exit"
fi
printf 'claude mcp add trustle -- "%s/trustle" mcp\n' "$bin"
echo '初期設定（hooks・育つ設計手帖・MCP・Rattle 接続）は、AI に「trustle-init」と話しかけてください。'
