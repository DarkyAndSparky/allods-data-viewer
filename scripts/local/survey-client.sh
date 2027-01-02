#!/usr/bin/env bash
# Surveys one Allods client folder with the `adv` tool (the short twin of survey-client.ps1:
# the same command outputs, and a report that quotes them instead of building tables).
#
# Usage, one client at a time:
#   ./survey-client.sh <client folder> [name]
#   ADV=/path/to/adv OUT=/path/to/output ./survey-client.sh <client folder>
#
# Writes ~/Downloads/BUILDS/survey-<name>/ with report.md and raw/; an existing non-empty folder
# is kept and a new one with the time in its name is made. The client is only read; databases are
# copied to a temporary folder and removed. Never commit the results.
set -euo pipefail

[ $# -ge 1 ] || { echo "usage: $0 <client folder> [name]" >&2; exit 1; }
client=$(cd "$1" && pwd)
name=${2:-$(basename "$client")}
here=$(cd "$(dirname "$0")" && pwd)
adv=${ADV:-}
for c in "$here/adv" "$here/adv.exe" "$here/../../target/release/adv" "$here/../../target/release/adv.exe"; do
    if [ -z "$adv" ] && [ -f "$c" ]; then adv=$c; fi
done
adv=${adv:-$(command -v adv || true)}
[ -n "$adv" ] || { echo "adv not found: build it (cargo build --release -p adv-cli) or set ADV" >&2; exit 1; }

out=${OUT:-$HOME/Downloads/BUILDS/survey-$name}
case "$out/" in "$client"/*) echo "the output folder must not be inside the client" >&2; exit 1 ;; esac
if [ -d "$out" ] && [ -n "$(ls -A "$out")" ]; then out=$out-$(date +%Y%m%d-%H%M%S); fi
raw=$out/raw
mkdir -p "$raw"
temp=$(mktemp -d)
mkdir "$temp/db"
# Only the folder made by mktemp above is removed.
trap 'rm -rf -- "${temp:?}"' EXIT

files() { find "$client" -type f ! -ipath "$client/*Mods/*" ! -ipath "$client/*Cache/*" ! -ipath "$client/*Logs/*" "$@"; }
count() { files "$@" | wc -l | tr -d ' '; }
paks=$(count -iname '*.pak')
[ "$paks" -gt 0 ] || { echo "no .pak files in $client" >&2; exit 1; }

# Runs adv; a failed step is noted and the survey goes on (exit code 2 is a partial result).
problems=()
run() {
    local file=$1 code=0
    shift
    echo "  adv $*"
    "$adv" "$@" >"$raw/$file" 2>"$temp/err" || code=$?
    local ext=log
    if [ "$code" != 0 ] && [ "$code" != 2 ]; then
        ext=err
        problems+=("adv $* -> exit $code")
    fi
    if [ -s "$temp/err" ]; then cp "$temp/err" "$raw/$file.$ext"; fi
}

run adv-version.txt -V
run census.txt census "$client"
run census.json census "$client" --json
run doctor.txt doctor "$client"
version_pak=$(files -iname Version.pak | head -n 1)
[ -z "$version_pak" ] || run version-pak.txt list "$version_pak" --long
run audio-scan.txt audio scan "$client"

i=0
while IFS= read -r dir; do
    i=$((i + 1))
    run "db-find-$i.txt" db find "$dir" -o "$temp/db/$i"
done < <(files -iname '*.pak' | sed 's|/[^/]*$||' | sort -u)
# pack.bin from the paks that usually hold it: a new client may have an unknown signature.
while IFS= read -r pak; do
    i=$((i + 1))
    base=$(basename "$pak")
    run "db-extract-$i.txt" extract "$pak" --output "$temp/db/$i/${base%.*}" --filter '*pack.bin'
done < <(files \( -iname 'Bin*.pak' -o -iname 'BaseLoc*.pak' -o -iname 'System*.pak' \) | sort)
# Only pack.bin is read (a 32-bit client also has one small database per map); the same one can
# come from both steps, so it is told apart by pak and entry name.
i=0
has32=
seen="|"
while IFS= read -r db; do
    from=${db#"$temp"/db/*/}
    key=${from//\//_}
    case "$key" in *_pack.bin) ;; *) continue ;; esac
    case "$seen" in *"|$key|"*) continue ;; esac
    seen="$seen$key|"
    i=$((i + 1))
    run "db-$i-info.txt" db info "$db"
    echo "Source: $from" >>"$raw/db-$i-info.txt"
    if grep -q '^Layout: 32-bit' "$raw/db-$i-info.txt"; then
        has32=1
        run "db-$i-sound.txt" db sound "$db"
    else
        run "db-$i-summary.txt" db summary "$db"
        run "db-$i-textures.txt" db textures "$db"
    fi
done < <(find "$temp/db" -type f | sort)
[ -z "$has32" ] || run bind-coverage.txt bind-coverage "$client"

{
    echo "# Client survey: $name"
    echo
    echo "- Date: $(date +%F); tool: $(cat "$raw/adv-version.txt")"
    echo "- Folders Mods, Cache and Logs are not counted."
    echo
    echo "| Client | Files | Paks | Mini | HiRes |"
    echo "|---|---|---|---|---|"
    echo "| $name | $(count) | $paks | $(count -iname '*Mini*.pak') | $(count -iname '*HiRes*.pak') |"
    for p in "$raw"/census.txt "$raw"/version-pak.txt "$raw"/audio-scan.txt \
        "$raw"/db-*-info.txt "$raw"/db-*-summary.txt "$raw"/bind-coverage.txt; do
        [ -s "$p" ] || continue
        printf '\n## %s\n\n```\n' "$(basename "$p")"
        cat "$p"
        printf '```\n'
    done
    printf '\n## Problems\n\n'
    if [ ${#problems[@]} -eq 0 ]; then echo "None."; else printf -- '- %s\n' "${problems[@]}"; fi
} >"$out/report.md"
echo "Done: $out/report.md"
