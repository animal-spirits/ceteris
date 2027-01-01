# What the gate scripts share (p4-gate.sh, p5-gate.sh): steps with their logs, programs copied out of cargo's way, and timings on a
# quiet machine. Reads OUT, the folder of the run's logs; the timings run in the worktree.
say() { echo "$(date -u +%H:%M:%SZ) $1"; }
stop() { say "stopped: $1"; exit 1; }
# step NAME COMMAND...: the command with its log, and a line here every 10 minutes
step() {
  local name=$1 log=$OUT/$1.log start=$SECONDS told=0; shift
  say "$name"
  "$@" > "$log" 2>&1 &
  local pid=$!
  while kill -0 "$pid" 2> /dev/null; do
    sleep 1
    local ran=$(((SECONDS - start) / 60))
    [ "$ran" -lt $((told + 10)) ] || { told=$ran; say "  $ran min: $(tail -n 1 "$log" | cut -c1-160)"; }
  done
  wait "$pid"; local rc=$?
  echo "$rc" > "$OUT/$name.exit"
  say "$name exit $rc after $((SECONDS - start)) s"
  return "$rc"
}
# The program that the build step NAME made for SOURCE, copied: cargo would build again before each run and heat the cores
built() { cp "$(sed -n "s|.*Executable $2 (\(.*\)).*|\1|p" "$OUT/$1.log" | tail -n 1)" "$OUT/$3" || stop "no program $3"; }
# What everything but the timing itself takes of the cores, percent of one core, every 20 seconds
others() {
  while sleep 20; do
    ps -axo pcpu=,command= | awk -v own="$OUT/flatness" 'index($0, own) == 0 { s += $1 } END { print s }'
  done
}
# flat NAME YEARS THREADS SECTIONS: one timing, once the machine is quiet or after 20 minutes
flat() {
  local name=$1
  for _ in $(seq 120); do [ "$(ps -axo pcpu= | awk '{ s += $1 } END { print (s < 150) }')" = 1 ] && break; sleep 10; done
  others > "$OUT/$name.others" & local watch=$!
  FLATNESS_YEARS=$2 FLATNESS_THREADS=$3 FLATNESS_SECTIONS=$4 FLATNESS_SPANS=$OUT/$name.csv step "$name" bench
  local rc=$?
  kill "$watch" 2> /dev/null; wait "$watch" 2> /dev/null
  [ ! -f tests/perf/flatness.md ] || cp tests/perf/flatness.md "$OUT/$name.md"
  return "$rc"
}
bench() { cd crates/ceteris-econ && exec "$OUT/flatness" --bench; }
