#!/bin/bash
set -euo pipefail
project_root="$(cd "$(dirname "$0")/.." && pwd)"
iconset_path="$project_root/target/AppIcon.iconset"
mkdir -p "$iconset_path"
for size in 16 32 128 256 512; do
    /usr/bin/sips -z "$size" "$size" "$project_root/assets/app-icon.png" --out "$iconset_path/icon_${size}x${size}.png" >/dev/null
    double_size=$((size * 2))
    /usr/bin/sips -z "$double_size" "$double_size" "$project_root/assets/app-icon.png" --out "$iconset_path/icon_${size}x${size}@2x.png" >/dev/null
done
/usr/bin/iconutil -c icns "$iconset_path" -o "$project_root/packaging/macos/AppIcon.icns"
