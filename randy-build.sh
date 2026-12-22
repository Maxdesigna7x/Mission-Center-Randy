#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export BUILD_ROOT="$PWD" CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
id=io.github.Maxdesigna7x.MissionCenterRandy
out="$PWD/build-randy"
bundle="$out/lib/mission-center-randy"
mkdir -p "$bundle"/{schemas,locale} "$out/share/applications"
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
blueprint-compiler batch-compile "$tmp" resources $(find resources/ui -name '*.blp' | sort)
glib-compile-resources resources/missioncenter.gresource.xml --sourcedir="$tmp" --sourcedir=resources --target="$bundle/missioncenter.gresource"
sed -e "s/io\.missioncenter\.MissionCenter/$id/g" \
    -e 's|/io/missioncenter/MissionCenter/|/io/github/Maxdesigna7x/MissionCenterRandy/|g' \
    -e 's/gettext-domain="missioncenter"/gettext-domain="mission-center-randy"/' \
    -e 's/"performance-page"/"apps-page"/' \
    -e '/name="window-width"/,+1s/>600</>1100</' \
    -e '/name="window-height"/,+1s/>400</>740</' \
    -e '/name="first-time-running"/,+1s/>true</>false</' \
    data/io.missioncenter.MissionCenter.gschema.xml >"$bundle/schemas/$id.gschema.xml"
glib-compile-schemas --strict "$bundle/schemas"
for file in po/*.po; do
    lang=$(basename "$file" .po)
    mkdir -p "$bundle/locale/$lang/LC_MESSAGES"
    msgfmt "$file" -o "$bundle/locale/$lang/LC_MESSAGES/mission-center-randy.mo"
done
hw=subprojects/magpie/platform-linux/hwdb
python3 "$hw/generate_hwdb.py" --output "$tmp" "$hw"/*.hwdb
install -m644 "$tmp/hw.db" "$bundle/hw.db"
for kind in scalable symbolic; do
    suffix=""
    if [[ $kind == symbolic ]]; then suffix=-symbolic; fi
    dir=icons/hicolor/$kind/apps
    install -Dm644 "data/$dir/io.missioncenter.MissionCenter$suffix.svg" "$out/share/$dir/$id$suffix.svg"
done
install -m644 randy.desktop "$out/share/applications/$id.desktop"
CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --locked --release --manifest-path subprojects/magpie/Cargo.toml
cargo rustc --locked -- -C opt-level=2
install -m755 subprojects/magpie/target/release/magpie "$bundle/randy-magpie"
install -m755 target/debug/missioncenter "$bundle/mission-center-randy"
install -m644 COPYING "$bundle/COPYING"
