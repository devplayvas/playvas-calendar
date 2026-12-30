#!/usr/bin/env bash
# Builds everything that a release consists of into target/setup.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
grep -q "\"FileVersion\", \"$version\"" crates/app/app.rc && grep -q "version=\"$version.0\"" crates/app/app.manifest || { echo "app.rc or app.manifest has another version than $version" >&2; exit 1; }
exe=$(scripts/build.sh | tail -1)
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
out=target/setup; rm -rf "$out"; mkdir -p "$out"
python3 scripts/third-party-notices.py > "$out/THIRD-PARTY-NOTICES.txt"
cp LICENSE "$out/"
name="PlayvasCalendar_${version}_x64-setup.exe"
makensis -V2 -WX "-DVERSION=$version" "-DEXE=$PWD/$exe" "-DNOTICES=$PWD/$out/THIRD-PARTY-NOTICES.txt" "-DOUT=$PWD/$out/$name" installer/setup.nsi
(cd "$out"; sha256sum "$name" > SHA256SUMS.txt; cat SHA256SUMS.txt)
