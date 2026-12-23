#!/usr/bin/env bash
# Runs all tests that need no Windows, every test binary at the same time.
set -euo pipefail
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
cd "$(dirname "$0")/.."
# A quarter of the processors, so that the fans stay quiet. CORES=24 uses as many as that.
cores="${CORES:-$(( ($(nproc) + 3) / 4 ))}"
taskset -cp "0-$((cores - 1))" $$ > /dev/null
renice -n 10 $$ > /dev/null
packages=(-p playvas-calendar-core -p playvas-calendar-store)
cargo test -q --no-run "${packages[@]}"
mapfile -t tests < <(cargo test --no-run "${packages[@]}" --message-format=json 2>/dev/null | jq -r 'select(.profile.test == true and .executable != null) | .executable')
[ ${#tests[@]} -gt 0 ] || { echo "no tests were built" >&2; exit 1; }
logs="$(mktemp -d)"; trap 'rm -r "$logs"' EXIT
declare -A running
for t in "${tests[@]}"; do "$t" > "$logs/$(basename "$t")" 2>&1 & running[$!]="$t"; done
failed=0
for pid in "${!running[@]}"; do wait "$pid" || { failed=1; cat "$logs/$(basename "${running[$pid]}")"; }; done
grep -h "^test result" "$logs"/* | sort
exit $failed
