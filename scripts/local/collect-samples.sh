#!/usr/bin/env bash
# Collects a small, private report about the game's .pak files for Allods Data Viewer (twin of collect-samples.ps1).
# Reads every .pak (ZIP) under the game folder and writes, to OUT_DIR:
#   report.txt        client files, per-pak summary, extension statistics
#   index/<pak>.csv   entry list: name, size, packed size
#   headers.txt       first 64 bytes (hex) of the smallest entries of every extension
#   samples/          up to PER_EXT of the smallest entries of every extension (each at most MAX_KB)
#   ../adv-samples.zip  all of the above in one file
# Nothing is uploaded. Nothing is modified in the game folder. The result is for sending to the project
# maintainer's assistant only; it must NEVER be committed to the repository.
# Needs: bash, unzip, zip, od, awk, find, sort.
# Usage: ./scripts/local/collect-samples.sh GAME_DIR [OUT_DIR] [PER_EXT] [MAX_KB]
set -euo pipefail

GAME_DIR="${1:-}"
if [ -z "$GAME_DIR" ] || [ "$GAME_DIR" = "-h" ] || [ "$GAME_DIR" = "--help" ]; then
  sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'; exit 2
fi
[ -d "$GAME_DIR" ] || { echo "Folder not found: $GAME_DIR" >&2; exit 1; }
for tool in unzip zip od awk find sort; do
  command -v "$tool" >/dev/null 2>&1 || { echo "Missing tool: $tool" >&2; exit 1; }
done
DESKTOP="$HOME/Desktop"; [ -d "$DESKTOP" ] || DESKTOP="$HOME"
OUT_DIR="${2:-$DESKTOP/adv-samples}"
PER_EXT="${3:-2}"
MAX_KB="${4:-300}"
MAX_BYTES=$((MAX_KB * 1024))
GAME_DIR="${GAME_DIR%/}"

rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR/index" "$OUT_DIR/samples"
REPORT="$OUT_DIR/report.txt"
HEADERS="$OUT_DIR/headers.txt"
ALL="$(mktemp)"; trap 'rm -f "$ALL"' EXIT
: > "$HEADERS"

{
  echo "Allods Data Viewer sample report, $(date '+%Y-%m-%d %H:%M')"
  echo "Game folder: $GAME_DIR"
  echo
  echo "== Top level files =="
  find "$GAME_DIR" -maxdepth 1 -type f -printf '%f  %s bytes\n' | sort
  echo
  echo "== Loose data files (not .pak), first 200 =="
  find "$GAME_DIR" -type f ! -iname '*.pak' ! -iname '*.exe' ! -iname '*.dll' -printf '%P  %s bytes\n' | head -200
  echo
} > "$REPORT"

# Escape the characters that unzip treats as patterns in an entry name.
escape_name() { printf '%s' "$1" | sed 's/[][*?\\]/\\&/g'; }

mapfile -d '' PAKS < <(find "$GAME_DIR" -type f -iname '*.pak' -print0 | sort -z)
echo "== Pak files: ${#PAKS[@]} ==" >> "$REPORT"
for pak in "${PAKS[@]}"; do
  base="$(basename "$pak")"
  psize="$(stat -c %s "$pak")"
  if ! listing="$(unzip -Z -l "$pak" 2>/dev/null)"; then
    echo "$base: cannot open as ZIP" >> "$REPORT"; continue
  fi
  # unzip -Z -l columns: perms ver os size type csize method date time name...
  printf '%s\n' "$listing" | awk -v pak="$pak" -v pakname="$base" -v idx="$OUT_DIR/index/$base.csv" '
    BEGIN { print "name,size,packed" > idx; n = 0 }
    NF >= 10 && $4 ~ /^[0-9]+$/ && $6 ~ /^[0-9]+$/ {
      name = $10; for (i = 11; i <= NF; i++) name = name " " $i
      if (name ~ /\/$/) next
      n++
      q = name; gsub(/"/, "\"\"", q)
      print "\"" q "\"," $4 "," $6 >> idx
      print pak "\t" pakname "\t" name "\t" $4 >> "'"$ALL"'"
    }
    END { printf "%s: %d entries, %d bytes\n", pakname, n, '"$psize"' }' >> "$REPORT"
done
echo >> "$REPORT"

echo "== Extensions across all paks ==" >> "$REPORT"
awk -F'\t' '{
  n = split($3, parts, "/"); f = parts[n]
  ext = ""; k = match(f, /\.[^.]*$/); if (k > 0) ext = tolower(substr(f, k))
  if (ext == "") ext = "(none)"
  cnt[ext]++; sum[ext] += $4
} END { for (e in cnt) printf "%-10s %7d entries %14d bytes\n", e, cnt[e], sum[e] }' "$ALL" | sort -k2,2nr >> "$REPORT"

# Headers and small samples: the smallest non-empty entries of every extension.
KEEP=$(( PER_EXT > 3 ? PER_EXT : 3 ))
awk -F'\t' '$4 > 0 {
  n = split($3, parts, "/"); f = parts[n]
  ext = ""; k = match(f, /\.[^.]*$/); if (k > 0) ext = tolower(substr(f, k))
  if (ext == "") ext = "(none)"
  print ext "\t" $4 "\t" $1 "\t" $2 "\t" $3
}' "$ALL" | sort -t$'\t' -k1,1 -k2,2n | awk -F'\t' -v keep="$KEEP" '{ if (++c[$1] <= keep) print }' |
while IFS=$'\t' read -r ext len pak pakname name; do
  # head closes the pipe early, so unzip may get SIGPIPE: that is expected, hence the final `true`.
  hex="$(unzip -p "$pak" -- "$(escape_name "$name")" 2>/dev/null | head -c 64 | od -An -tx1 -v | tr -s ' \n' ' ' | tr 'a-f' 'A-F' | sed 's/^ //; s/ $//'; true)"
  echo "$ext | $pakname | $name | $len bytes | $hex" >> "$HEADERS"
  copied_file="$OUT_DIR/.copied_$(printf '%s' "$ext" | tr -c 'A-Za-z0-9' '_')"
  copied=0; [ -f "$copied_file" ] && copied="$(cat "$copied_file")"
  if [ "$copied" -lt "$PER_EXT" ] && [ "$len" -le "$MAX_BYTES" ]; then
    safe="${pakname}__${name//\//__}"
    unzip -p "$pak" -- "$(escape_name "$name")" > "$OUT_DIR/samples/$safe" 2>/dev/null || true
    echo $((copied + 1)) > "$copied_file"
  fi
done
rm -f "$OUT_DIR"/.copied_*

ZIP="$(dirname "$OUT_DIR")/adv-samples.zip"
rm -f "$ZIP"
( cd "$OUT_DIR" && zip -qr "$ZIP" . )
echo "Done. Send this file: $ZIP"
