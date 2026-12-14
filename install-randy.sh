#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ ${1:-} != --prebuilt ]]; then
    ./randy-build.sh
fi
root="$HOME/.local"
id=io.github.Maxdesigna7x.MissionCenterRandy
dir=lib/mission-center-randy
test -x "build-randy/$dir/mission-center-randy"
test -x "build-randy/$dir/randy-magpie"
mkdir -p "$root/bin" "$root/lib" "$root/share/applications"
cp -a --remove-destination "build-randy/$dir" "$root/lib/"
cp -a build-randy/share/icons "$root/share/"
ln -sfn "../$dir/mission-center-randy" "$root/bin/mission-center-randy"
sed "s|^Exec=.*|Exec=\"$root/bin/mission-center-randy\"|" "build-randy/share/applications/$id.desktop" >"$root/share/applications/$id.desktop"
echo "Mission Center Randy instalado en $root/bin"
