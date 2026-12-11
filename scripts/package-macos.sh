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
if [[ ! -f "$project_root/packaging/macos/AppIcon.icns" || "$project_root/assets/app-icon.png" -nt "$project_root/packaging/macos/AppIcon.icns" ]]; then
    "$project_root/scripts/build-macos-icon.sh"
fi
app_path="$project_root/target/release/报销单助手.app"
mkdir -p "$app_path/Contents/MacOS" "$app_path/Contents/Resources"
cp "$project_root/target/release/auto_reimburse" "$app_path/Contents/MacOS/auto_reimburse"
cp "$project_root/packaging/macos/Info.plist" "$app_path/Contents/Info.plist"
cp "$project_root/packaging/macos/AppIcon.icns" "$app_path/Contents/Resources/AppIcon.icns"
chmod +x "$app_path/Contents/MacOS/auto_reimburse"
/usr/bin/plutil -lint "$app_path/Contents/Info.plist"
# An ad-hoc signature is sufficient for a locally built application.
/usr/bin/codesign --force --sign - "$app_path"
echo "已生成应用：$app_path"
echo "请在 Finder 中双击此 .app，直接启动图形界面。"

release_dir="$project_root/target/releases"
mkdir -p "$release_dir"
version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app_path/Contents/Info.plist")"
architecture="$(uname -m)"
archive_name="auto-reimburse-v${version}-macos-${architecture}.zip"
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$app_path" "$release_dir/$archive_name"
(cd "$release_dir" && /usr/bin/shasum -a 256 "$archive_name" > "$archive_name.sha256")
echo "GitHub Release 附件：$release_dir/$archive_name"
echo "校验文件：$release_dir/$archive_name.sha256"
