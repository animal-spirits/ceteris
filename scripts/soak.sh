#!/usr/bin/env bash
# P7 soak (#612): the calibrated pack (CETERIS_PACK) for TICKS monthly ticks (default 1200, 100
# years) at each thread count, with peak memory. Every tick asserts the invariants (a violation
# halts); the per-tick state and journal hashes must be identical across thread counts.
# Usage: soak.sh [TICKS] [THREADS...]   (default threads: 1 and 0 = all cores)
set -euo pipefail
ticks=${1:-1200}
shift || true
threads=("${@:-1 0}")
read -r -a threads <<<"${threads[*]}"
cargo build --release -p ceteris-econ --example identity
bin=target/release/examples/identity
if [[ $(uname) == Darwin ]]; then tm=(/usr/bin/time -l)
elif [[ -x /usr/bin/time ]]; then tm=(/usr/bin/time -v)
else tm=(); fi
out=${SOAK_OUT:-$(mktemp -d)}
echo "load: $(uptime)"
for t in "${threads[@]}"; do
  "${tm[@]}" "$bin" --ticks "$ticks" --threads "$t" >"$out/hashes-$t.txt" 2>"$out/time-$t.txt"
  grep -E 'maximum resident|Maximum resident' "$out/time-$t.txt" | sed "s/^/threads $t: /"
done
first=${threads[0]}
for t in "${threads[@]:1}"; do
  cmp "$out/hashes-$first.txt" "$out/hashes-$t.txt" && echo "threads $first and $t: identical"
done
echo "final: $(tail -1 "$out/hashes-$first.txt")"
