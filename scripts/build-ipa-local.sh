#!/usr/bin/env bash
# Build OpenSchool's iOS IPA on Linux with the locally installed xtool.
# Day builds the Rust static library; xtool packages a temporary UIKit host.

set -euo pipefail

readonly SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd)"

install_ipa=false
sign_ipa=false
skip_checks=false
output=""
native_assets_ipa=""

usage() {
  cat <<'EOF'
Usage: scripts/build-ipa-local.sh [options]

Build an arm64 iOS IPA locally on Linux through xtool.

Options:
  --output PATH  Destination IPA path. Default: build/OpenSchool-build<N>.ipa
  --native-assets-ipa PATH
                 IPA containing the previously compiled Day native assets.
  --sign         Ask xtool to sign the IPA with its configured Apple account.
  --install      Install the IPA with xtool after packaging (implies --sign).
  --skip-checks  Skip the preliminary Rust iOS check.
  -h, --help     Show this help.

Requirements: day 0.7.1, xtool, Swift 6.4, Rust target aarch64-apple-ios,
and an installed xtool Darwin SDK. An xtool Apple account is needed only for
--sign or --install. The default build is unsigned.
EOF
}

die() { printf 'error: %s\n' "$*" >&2; exit 1; }

while (($#)); do
  case "$1" in
    --output) (($# >= 2)) || die '--output needs a path'; output="$2"; shift ;;
    --native-assets-ipa) (($# >= 2)) || die '--native-assets-ipa needs a path'; native_assets_ipa="$2"; shift ;;
    --sign) sign_ipa=true ;;
    --install) install_ipa=true; sign_ipa=true ;;
    --skip-checks) skip_checks=true ;;
    -h|--help) usage; exit 0 ;;
    *) die "unknown option: $1 (use --help)" ;;
  esac
  shift
done

for command in day xtool cargo unzip plutil file; do
  command -v "$command" >/dev/null || die "$command was not found"
done
[[ "$(day --version)" == day\ 0.7.1* ]] || die 'this project requires day 0.7.1'

sdk_root="$HOME/.swiftpm/swift-sdks/darwin.artifactbundle"
[[ -d "$sdk_root" ]] || die 'Darwin SDK is missing; run: xtool sdk install'
iphone_sdk="$(find "$sdk_root" -type d -name 'iPhoneOS.sdk' -print -quit)"
[[ -n "$iphone_sdk" ]] || die 'iPhoneOS SDK was not found in the xtool Darwin SDK'

swiftc_path="$(command -v swiftc || true)"
[[ -n "$swiftc_path" ]] || die 'Swift compiler was not found'
swiftc_path="$(readlink -f "$swiftc_path")"

# xtool clears LD_LIBRARY_PATH for SwiftBuild. Swiftly's Linux toolchain needs
# these compatibility names on Arch-like systems.
if ! env -i PATH=/usr/bin:/bin "$swiftc_path" --version >/dev/null 2>&1; then
  swift_root="$(cd -- "$(dirname -- "$swiftc_path")/.." && pwd)"
  swift_linux_lib="$swift_root/lib/swift/linux"
  [[ -d "$swift_linux_lib" ]] || die "unsupported Swift layout: $swiftc_path"
  [[ -e /usr/lib/libncursesw.so.6 && -e /usr/lib/libtinfo.so.6 ]] || die 'Swift is missing ncurses/tinfo compatibility libraries'
  ln -sfn /usr/lib/libncursesw.so.6 "$swift_linux_lib/libncurses.so.6"
  ln -sfn /usr/lib/libtinfo.so.6 "$swift_linux_lib/libtinfo.so.6"
  env -i PATH=/usr/bin:/bin "$swiftc_path" --version >/dev/null || die 'could not make Swift runnable for xtool'
fi

cd "$PROJECT_DIR"
if ! "$skip_checks"; then
  cargo check --target aarch64-apple-ios --no-default-features --features uikit --locked
fi

day prepare -t ios-uikit

build_root="$PROJECT_DIR/build/day/xtool/Release"
mkdir -p "$build_root"
PLATFORM_NAME=iphoneos CONFIGURATION=Release ARCHS=arm64 \
BUILT_PRODUCTS_DIR="$build_root" PROJECT_DIR="$PROJECT_DIR/platform/ios" \
SDKROOT="$iphone_sdk" day xcode-backend build

static_library="$build_root/day/libdayapp.a"
[[ -s "$static_library" ]] || die 'Day did not produce libdayapp.a'
build_number="$(sed -nE 's/^build = ([0-9]+)$/\1/p' Day.toml)"
[[ -n "$build_number" ]] || die 'could not read the build number from Day.toml'

if [[ -z "$output" ]]; then
  output="$PROJECT_DIR/build/OpenSchool-build${build_number}.ipa"
elif [[ "$output" != /* ]]; then
  output="$PROJECT_DIR/$output"
fi
mkdir -p "$(dirname -- "$output")"

temporary_root="$(mktemp -d "${TMPDIR:-/tmp}/openschool-xtool.XXXXXX")"
cleanup() {
  if [[ "${KEEP_XTOOL_TMP:-0}" == 1 ]]; then
    printf 'Keeping temporary build files: %s\n' "$temporary_root" >&2
  else
    rm -rf -- "$temporary_root"
  fi
}
trap cleanup EXIT

pieces_source="$PROJECT_DIR/build/day/ios/DayPieces"
[[ -f "$pieces_source/Package.swift" ]] || die 'Day did not generate its UIKit Swift package'
cp -a "$pieces_source" "$temporary_root/DayPieces"
rm -rf -- "$temporary_root/DayPieces/.build"

# Linux xtool 1.24 cannot execute Apple's arm64 actool. This is a generated
# SVG catalog that OpenSchool's UIKit bridge does not use; real app resources
# are copied below.
rm -rf -- "$temporary_root/DayPieces/Sources/DayPieces/Media.xcassets"
sed -i 's/resources: \[\.process("Media\.xcassets")\]/resources: []/' "$temporary_root/DayPieces/Package.swift"
# Day resolves these providers only by Objective-C name. SwiftPM's release
# linker cannot see that lookup, so expose the generated provider types and
# reference them directly from the executable target below.
provider_source="$temporary_root/DayPieces/Sources/DayPieces/_DayViews.swift"
[[ -f "$provider_source" ]] || die 'Day did not generate SwiftUI provider classes'
sed -i 's/^final class DayView_OpenSchoolViews_/public final class DayView_OpenSchoolViews_/' "$provider_source"
sed -i 's/^    override func body(/    public override func body(/' "$provider_source"

mkdir -p "$temporary_root/Sources/OpenSchoolApp" "$temporary_root/Sources/OpenSchoolLog/include" "$temporary_root/Resources"
cp -a "$PROJECT_DIR/resource/assets" "$temporary_root/Resources/assets"
cp "$PROJECT_DIR/platform/ios/Runner/nslog_bridge.m" "$temporary_root/Sources/OpenSchoolLog/nslog_bridge.m"

# The Darwin actool bundled with the SDK cannot run on Linux. Reuse the
# precompiled Day asset catalog from a known-good IPA so UIKit can still load
# all generated native vectors and controls from DayPieces' resource bundle.
if [[ -z "$native_assets_ipa" ]]; then
  # Prefer the matching IPA produced by macOS/Xcode. It is the authoritative
  # source for both compiled UIKit assets and the complete processed plist.
  for candidate in "$HOME/Downloads/OpenSchool-build${build_number}-gh-xcode.ipa" "$HOME"/Downloads/OpenSchool-build*.ipa "$PROJECT_DIR"/dist/*.ipa; do
    [[ -f "$candidate" ]] || continue
    if unzip -Z1 "$candidate" 'Payload/*.app/DayPieces_DayPieces.bundle/Assets.car' 2>/dev/null | grep -q .; then
      native_assets_ipa="$candidate"
      break
    fi
  done
fi
[[ -f "$native_assets_ipa" ]] || die 'a prior OpenSchool IPA with Day native assets is required; pass --native-assets-ipa PATH'
mkdir -p "$temporary_root/Resources/DayPieces_DayPieces.bundle"
unzip -p "$native_assets_ipa" 'Payload/*.app/DayPieces_DayPieces.bundle/Assets.car' > "$temporary_root/Resources/DayPieces_DayPieces.bundle/Assets.car"
unzip -p "$native_assets_ipa" 'Payload/*.app/DayPieces_DayPieces.bundle/Info.plist' > "$temporary_root/Resources/DayPieces_DayPieces.bundle/Info.plist"
[[ -s "$temporary_root/Resources/DayPieces_DayPieces.bundle/Assets.car" ]] || die 'the reference IPA has no Day native asset catalog'

# xtool cannot run Apple's `actool` on Linux. Reuse the host catalog and icon
# files from the matching Xcode IPA, just as we do for DayPieces' catalog.
unzip -p "$native_assets_ipa" 'Payload/*.app/Assets.car' > "$temporary_root/Resources/Assets.car"
unzip -p "$native_assets_ipa" 'Payload/*.app/AppIcon60x60@2x.png' > "$temporary_root/Resources/AppIcon60x60@2x.png"
unzip -p "$native_assets_ipa" 'Payload/*.app/AppIcon76x76@2x~ipad.png' > "$temporary_root/Resources/AppIcon76x76@2x~ipad.png"
[[ -s "$temporary_root/Resources/Assets.car" ]] || die 'the reference IPA has no application asset catalog'

cat > "$temporary_root/Sources/OpenSchoolLog/include/OpenSchoolLog.h" <<'EOF'
void openschool_nslog(const char *msg);
EOF
cat > "$temporary_root/Sources/OpenSchoolApp/OpenSchoolMain.swift" <<'EOF'
import UIKit
import DayPieces

@_silgen_name("day_main")
private func day_main()

// Retain providers whose names Day discovers dynamically with NSClassFromString.
// This direct executable reference prevents SwiftPM's release dead-strip pass
// from removing the provider object files.
@inline(never)
private func retainDayViewProviders() {
    let providers: [AnyClass] = [
        DayView_OpenSchoolViews_GlassButtonView.self,
        DayView_OpenSchoolViews_GlassCardView.self,
        DayView_OpenSchoolViews_GlassHeaderView.self,
        DayView_OpenSchoolViews_GlassNavBarView.self,
        DayView_OpenSchoolViews_GlassStatusCapsuleView.self,
    ]
    precondition(providers.count == 5)
}

@main
struct OpenSchoolMain {
    static func main() {
        retainDayViewProviders()
        day_main()
    }
}
EOF
cat > "$temporary_root/Package.swift" <<EOF
// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "OpenSchoolApp",
    platforms: [.iOS(.v16)],
    products: [.library(name: "OpenSchoolApp", targets: ["OpenSchoolApp"])],
    dependencies: [.package(path: "$temporary_root/DayPieces")],
    targets: [
        .target(name: "OpenSchoolLog"),
        .target(
            name: "OpenSchoolApp",
            dependencies: ["OpenSchoolLog", .product(name: "DayPieces", package: "DayPieces")],
            linkerSettings: [.unsafeFlags([
                "-Xlinker", "-force_load", "-Xlinker", "$static_library",
                // Keep Objective-C class-bearing objects from static Swift
                // packages. Lottie and Day register several of them by name.
                "-Xlinker", "-ObjC",
                // Day discovers these Objective-C providers by name.  Marking
                // their class symbols as linker roots keeps SwiftPM's release
                // dead-strip pass from dropping the generated _DayViews.o.
                "-Xlinker", "-u", "-Xlinker", "_OBJC_CLASS_\$_DayView_OpenSchoolViews_GlassButtonView",
                "-Xlinker", "-u", "-Xlinker", "_OBJC_CLASS_\$_DayView_OpenSchoolViews_GlassCardView",
                "-Xlinker", "-u", "-Xlinker", "_OBJC_CLASS_\$_DayView_OpenSchoolViews_GlassHeaderView",
                "-Xlinker", "-u", "-Xlinker", "_OBJC_CLASS_\$_DayView_OpenSchoolViews_GlassNavBarView",
                "-Xlinker", "-u", "-Xlinker", "_OBJC_CLASS_\$_DayView_OpenSchoolViews_GlassStatusCapsuleView",
            ])]
        ),
    ]
)
EOF
# Keep the full metadata that the known-good Xcode IPA received.  The local
# host only changes the build-dependent values; the rest (device families,
# minimum iOS, icon declarations, scene manifest) stays exactly aligned with
# the Xcode package.
unzip -p "$native_assets_ipa" 'Payload/*.app/Info.plist' > "$temporary_root/Info.plist"
[[ -s "$temporary_root/Info.plist" ]] || die 'the reference IPA has no application Info.plist'
plutil -replace CFBundleDisplayName -string OpenSchool "$temporary_root/Info.plist"
plutil -replace CFBundleExecutable -string OpenSchoolApp "$temporary_root/Info.plist"
plutil -replace CFBundleIdentifier -string by.openschool.app "$temporary_root/Info.plist"
plutil -replace CFBundleName -string OpenSchoolApp "$temporary_root/Info.plist"
plutil -replace CFBundleShortVersionString -string 0.1.0 "$temporary_root/Info.plist"
plutil -replace CFBundleVersion -string "$build_number" "$temporary_root/Info.plist"
plutil -replace DayWindowMinHeight -string 400 "$temporary_root/Info.plist"
plutil -replace DayWindowMinWidth -string 320 "$temporary_root/Info.plist"
cat > "$temporary_root/xtool.yml" <<'EOF'
version: 1
bundleID: by.openschool.app
product: OpenSchoolApp
infoPath: Info.plist
resources:
  - Resources/assets
  - Resources/DayPieces_DayPieces.bundle
  - Resources/Assets.car
  - Resources/AppIcon60x60@2x.png
  - Resources/AppIcon76x76@2x~ipad.png
EOF

xtool_args=(dev build --configuration release --ipa)
"$sign_ipa" && xtool_args+=(--sign)
(
  cd "$temporary_root"
  APPIMAGE_EXTRACT_AND_RUN="${APPIMAGE_EXTRACT_AND_RUN:-1}" xtool "${xtool_args[@]}"
)

ipa="$temporary_root/xtool/OpenSchoolApp.ipa"
[[ -s "$ipa" ]] || die 'xtool finished without an IPA'
unzip -p "$ipa" 'Payload/*.app/Info.plist' > "$temporary_root/Info-built.plist"
plutil -p "$temporary_root/Info-built.plist" | grep -Fq '"CFBundleIdentifier" => "by.openschool.app"' || die 'IPA has an unexpected bundle identifier'
plutil -p "$temporary_root/Info-built.plist" | grep -Fq "\"CFBundleVersion\" => \"$build_number\"" || die 'IPA has an unexpected build number'
unzip -p "$ipa" 'Payload/*.app/OpenSchoolApp' > "$temporary_root/OpenSchoolApp"
file "$temporary_root/OpenSchoolApp" | grep -Fq 'Mach-O 64-bit arm64 executable' || die 'IPA does not contain an arm64 executable'
unzip -l "$ipa" | grep -Fq 'assets/animations/duck_login.json' || die 'IPA is missing application assets'
unzip -l "$ipa" | grep -Fq 'DayPieces_DayPieces.bundle/Assets.car' || die 'IPA is missing Day native assets'
# Do not pipe `strings` into `grep -q` here: with `pipefail`, grep exits as
# soon as it finds the provider and makes strings report SIGPIPE, turning a
# successful verification into a false build failure.
grep -aFq 'DayView_OpenSchoolViews_GlassButtonView' "$temporary_root/OpenSchoolApp" || die 'IPA is missing native SwiftUI providers'

cp "$ipa" "$output"
printf '\nIPA ready: %s\n' "$output"
if "$install_ipa"; then
  APPIMAGE_EXTRACT_AND_RUN="${APPIMAGE_EXTRACT_AND_RUN:-1}" xtool install "$output"
fi
