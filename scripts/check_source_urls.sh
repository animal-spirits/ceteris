#!/usr/bin/env bash
# Detect upstream drift of pinned source files: HEAD every non-manual entry, compare the
# advertised size to the pin, and re-hash files up to MAX_BYTES.
# Usage: scripts/check_source_urls.sh [MANIFEST.toml ...]   (default: fetch.toml and validation.toml)
# Env: MAX_BYTES (default 5242880) hash limit; JOBS (default 8) parallel requests.
# Exit 0 when nothing drifted, 1 on drift or an unreachable URL, 2 on usage error.
set -euo pipefail
cd "$(dirname "$0")/.."

config=crates/ceteris-pack/config
manifests=("$@")
[ ${#manifests[@]} -gt 0 ] || manifests=("$config/fetch.toml" "$config/validation.toml")
export MAX_BYTES=${MAX_BYTES:-5242880}

check_one() {
  local name=$1 url=$2 sha=$3 bytes=$4 head len tmp
  # Only web addresses, passed to curl as the address and never as options.
  case $url in
    https://*|http://*) ;;
    *) echo "FAIL $name url is not http(s)"; return ;;
  esac
  [[ $bytes =~ ^[0-9]+$ ]] || { echo "FAIL $name bytes is not a number"; return; }
  head=$(curl -sSIL --max-time 60 --proto =http,https --proto-redir =http,https -w '\n%{http_code}' --url "$url" 2>&1) || { echo "FAIL $name unreachable"; return; }
  local code=${head##*$'\n'}
  [[ $code =~ ^2 ]] || { echo "FAIL $name http $code"; return; }
  len=$(printf '%s\n' "$head" | tr -d '\r' | awk 'tolower($1) == "content-length:" { l = $2 } END { print l }')
  if [ -n "$len" ] && [ "$len" != "$bytes" ]; then
    echo "DRIFT $name size $bytes -> $len"
    return
  fi
  if [ "$bytes" -le "$MAX_BYTES" ]; then
    tmp=$(mktemp)
    if curl -sSL --max-time 120 --proto =http,https --proto-redir =http,https -o "$tmp" --url "$url" && [ "$(sha256sum "$tmp" | cut -d' ' -f1)" = "$sha" ]; then
      echo "ok $name"
    else
      echo "DRIFT $name sha256"
    fi
    rm -f "$tmp"
  else
    echo "ok $name (size only)"
  fi
}
export -f check_one

for m in "${manifests[@]}"; do
  [ -f "$m" ] || { echo "no such manifest: $m" >&2; exit 2; }
done

results=$(python3 -I - "${manifests[@]}" <<'PY' |
import sys, tomllib
for path in sys.argv[1:]:
    with open(path, "rb") as f:
        for e in tomllib.load(f).get("file", []):
            if not e.get("manual"):
                print(e["name"], e["url"], e["sha256"], e["bytes"], sep="\t")
PY
  xargs -d '\n' -P "${JOBS:-8}" -I{} bash -c 'IFS=$'"'"'\t'"'"' read -r n u s b <<<"$1"; check_one "$n" "$u" "$s" "$b"' _ {})
printf '%s\n' "$results"
! grep -qE '^(DRIFT|FAIL)' <<<"$results"
