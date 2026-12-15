#!/usr/bin/env bash
# 在 Mac 上安装 Xcode 命令行工具和 Rust 1.90 或更高版本。
# 如需交叉编译，先用 rustup target add 安装对应的 Rust 目标。
#   rustup target add aarch64-apple-darwin x86_64-apple-darwin
#   bash native/packaging/mac.sh arm64
#   bash native/packaging/mac.sh x64
# 省略参数时按当前 Mac 的架构构建。使用本地临时签名，不包含开发者身份或公证。
set -euo pipefail

if [[ "$(uname -s)" != Darwin ]]; then
    echo "请在 macOS 上运行此脚本。" >&2
    exit 1
fi
case "${1:-$(uname -m)}" in
    arm64|aarch64) target=aarch64-apple-darwin; arch=arm64 ;;
    x64|x86_64) target=x86_64-apple-darwin; arch=x64 ;;
    *) echo "用法为 bash native/packaging/mac.sh [arm64|x64]" >&2; exit 2 ;;
esac
for utility in cargo sips iconutil plutil codesign ditto; do
    if ! command -v "$utility" >/dev/null; then
        echo "缺少工具 $utility，请检查 Rust 和 Xcode 命令行工具。" >&2
        exit 1
    fi
done

cd "$(dirname "$0")/.."
version="$(sed -nE 's/^version[[:space:]]*=[[:space:]]*"([0-9]+\.[0-9]+\.[0-9]+)".*/\1/p' Cargo.toml)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "无法读取版本号。" >&2; exit 1; }
export MACOSX_DEPLOYMENT_TARGET=11.0
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --locked --release --features desktop --bin zak-daily --target "$target"

out="$CARGO_TARGET_DIR/$target/release"
stage="$(mktemp -d "$out/zak-bundle.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
contents="$stage/Zak Daily.app/Contents"
icons="$stage/AppIcon.iconset"
mkdir -p "$contents/MacOS" "$contents/Resources" "$icons"
install -m 755 "$out/zak-daily" "$contents/MacOS/Zak Daily"

# 用项目内的图标准备普通和 Retina 显示尺寸。
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        pixels=$((size * scale))
        suffix=""
        if [[ "$scale" == 2 ]]; then suffix="@2x"; fi
        sips -z "$pixels" "$pixels" assets/icon-512.png \
            --out "$icons/icon_${size}x${size}${suffix}.png" >/dev/null
    done
done
iconutil -c icns "$icons" -o "$contents/Resources/AppIcon.icns"

cat >"$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>zh_CN</string>
  <key>CFBundleDisplayName</key><string>Zak Daily</string>
  <key>CFBundleExecutable</key><string>Zak Daily</string>
  <key>CFBundleIconFile</key><string>AppIcon.icns</string>
  <key>CFBundleIdentifier</key><string>com.zakdaily.desktop</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>Zak Daily</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$stage/Zak Daily.app"
codesign --verify --strict --deep "$stage/Zak Daily.app"
zip="$out/Zak-Daily-$version-macOS-$arch.zip"
ditto -c -k --keepParent "$stage/Zak Daily.app" "$stage/verified.zip"
mv "$stage/verified.zip" "$zip"
printf '已生成 %s\n' "$zip"
