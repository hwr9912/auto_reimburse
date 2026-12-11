#!/bin/bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "此脚本用于在 macOS 上生成 .app。" >&2
    exit 1
fi
project_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$project_root"
# Keep the output location stable, independent of a global Cargo target setting.
cargo build --release --locked --target-dir "$project_root/target"
app_path="$project_root/target/release/报销单助手.app"
mkdir -p "$app_path/Contents/MacOS" "$app_path/Contents/Resources"
cp "$project_root/target/release/auto_reimburse" "$app_path/Contents/MacOS/auto_reimburse"
cp "$project_root/packaging/macos/Info.plist" "$app_path/Contents/Info.plist"
chmod +x "$app_path/Contents/MacOS/auto_reimburse"
/usr/bin/plutil -lint "$app_path/Contents/Info.plist"
# An ad-hoc signature is sufficient for a locally built application.
/usr/bin/codesign --force --sign - "$app_path"
echo "已生成应用：$app_path"
echo "请在 Finder 中双击此 .app，直接启动图形界面。"
