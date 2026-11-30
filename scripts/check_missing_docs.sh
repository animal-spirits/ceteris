#!/usr/bin/env bash
# Holds each library crate's count of undocumented public items to scripts/missing-docs.toml
# (RFC 0394): fails when a count rises, when it falls without the baseline, or when a crate at
# zero lacks #![warn(missing_docs)].
set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
baseline="$root/scripts/missing-docs.toml"

out="$(cd "$root" && cargo clippy --workspace --lib --message-format=short --color never \
  -- -W missing_docs 2>&1)" || { echo "$out" >&2; exit 1; }
counts="$(grep -E '^crates/[^/]+/.*warning: missing documentation' <<<"$out" \
  | sed -E 's#^(crates/[^/]+)/.*#\1#' | sort | uniq -c | awk '{print $2, $1}')"

status=0
declare -A want
while IFS='=' read -r key value; do
  key="$(tr -d ' "' <<<"$key")"
  [[ -z "$key" || "$key" == \#* ]] && continue
  want[$key]="$(tr -d ' ' <<<"$value")"
done <"$baseline"

declare -A got
while read -r crate n; do
  [ -n "$crate" ] && got[$crate]=$n
done <<<"$counts"

for crate in $(printf '%s\n' "${!want[@]}" "${!got[@]}" | sort -u); do
  w="${want[$crate]:-0}" g="${got[$crate]:-0}"
  if [ "$g" -gt "$w" ]; then
    echo "$crate: $g undocumented public items, baseline $w; document the new items" >&2
    status=1
  elif [ "$g" -lt "$w" ]; then
    if [ "$g" -eq 0 ]; then
      echo "$crate: fully documented; remove it from scripts/missing-docs.toml and add #![warn(missing_docs)] to its lib.rs" >&2
    else
      echo "$crate: $g undocumented public items, baseline $w; lower the baseline to $g" >&2
    fi
    status=1
  fi
done

for lib in "$root"/crates/*/src/lib.rs; do
  crate="crates/$(basename "$(dirname "$(dirname "$lib")")")"
  if [ -z "${want[$crate]:-}" ] && ! grep -q '^#!\[warn(missing_docs)\]' "$lib"; then
    echo "$crate: not in the baseline, so its lib.rs needs #![warn(missing_docs)]" >&2
    status=1
  fi
done

[ "$status" -eq 0 ] && echo "missing docs: every crate at its baseline"
exit "$status"
