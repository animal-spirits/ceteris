#!/usr/bin/env bash
# Every line of the P4 gate on one commit, on the full pack (specs/p4/PLAN.md Branch H, spec 19.2, 21.1 and 21.2): the literature
# benchmark, which refreshes the pack's tables and calibrates it at this commit, then births, lives, people and cities of 2010 beside
# the United Nations', people conserved over 100 years, and the tick with the population on. About a night on a Mac with 14 cores. The
# limits stand in `p4_report.rs`, `flagship_score.sh` and below, as they stood before the run. The verdict is the owner's; this only
# prints which lines are within their limits.
#
#   mkdir -p ~/ceteris-logs/p4-gate; WT=<clean worktree at the commit, with data/cache> PACK=<full pack> \
#     nohup caffeinate -imsu bash scripts/p4-gate.sh > ~/ceteris-logs/p4-gate/run.log 2>&1 &
#
# ONLY="figures speed" runs some of: literature figures rules people speed; `rules` is figures again with each rule that is off by default. RUN=<a finished run of flagship.sh at this commit> takes its pack
# instead of a new one. Reads PACK. Writes logs to new folders in ~/ceteris-logs, a pack in the benchmark's, and WT's build; fetches the
# source files that are missing from data/cache, as `pack fetch` does; puts back the two report files that the timings change in WT.
# Pushes, commits and deletes nothing and blesses no golden. A failed step doesn't stop the others.
set -uo pipefail
WT=${WT:?path of a clean worktree} YEARS=${YEARS:-20}
OUT=${OUT:-$HOME/ceteris-logs/p4-gate/$(date +%m%d-%H%M%S)}
mkdir -p "$OUT"
. "$WT/scripts/gate_lib.sh"
wants() { case " ${ONLY:-literature figures rules people speed} " in *" $1 "*) ;; *) false ;; esac; }

cd "$WT" || exit 1
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $WT"
trap 'git -C "$WT" checkout --quiet -- tests/perf/flatness.md tests/perf/history.csv' EXIT
say "code $(git log -1 --format='%H %s')"

RUN=${RUN:-}
if [ -z "$RUN" ] && wants literature; then
  step literature-start scripts/flagship.sh "${PACK:?path of the full pack}" || stop "$(tail -n 5 "$OUT/literature-start.log")"
  RUN=$(sed -n 's/^started: //p' "$OUT/literature-start.log")
  waiting() { while [ ! -f "$RUN/exit" ]; do sleep 20; tail -n 1 "$RUN/run.log"; done; return "$(cat "$RUN/exit")"; }
  step literature waiting
fi
[ -z "$RUN" ] || PACK=$RUN/pack
[ -f "${PACK:?neither RUN nor PACK}/econ_calib.arrow" ] || stop "$PACK is not calibrated"
say "calibration $(python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest()[:16])' "$PACK/econ_calib.arrow")"

export RUST_BACKTRACE=1 CETERIS_REQUIRE_DATA=1 CETERIS_PACK=$PACK
CORES=$(getconf _NPROCESSORS_ONLN)
step build cargo test --release --no-run -p ceteris-calibrate --test p4_report || { tail "$OUT/build.log"; stop "build failed"; }
step build-bench cargo bench --no-run -p ceteris-econ --bench flatness || { tail "$OUT/build-bench.log"; stop "build failed"; }
built build tests/p4_report.rs p4_report
built build-bench benches/flatness.rs flatness
report() { cd crates/ceteris-calibrate && exec "$OUT/p4_report" --nocapture --ignored; }

if wants figures; then step figures report; fi
report_with() { export P4_WITH=$1; report; }
RULES="small_families school_trend"
if wants rules; then
  # the test of section.school_trend on people of 2000 (RFC 0735, limit 2)
  step paces cargo test --release -p ceteris-econ-io --test population_ci -- the_schooling --nocapture
  for r in $RULES; do step "with-$r" report_with "section.$r"; done
fi
if wants speed; then
  for i in 1 2 3; do
    flat "plain-$i" "$YEARS" "$CORES" ""
    flat "people-$i" "$YEARS" "$CORES" section.population
  done
fi
if wants people; then flat people-century 100 "$CORES" section.population; fi

for f in literature figures paces $(printf "with-%s " $RULES); do
  [ ! -f "$OUT/$f.log" ] || { echo "== $f"; grep -vE '^(running|test |$)' "$OUT/$f.log" | cut -c1-400; }
done
[ -z "$RUN" ] || cat "$RUN/result.md"
python3 - "$OUT" <<'PY'
import csv, pathlib, statistics as st, sys
out = pathlib.Path(sys.argv[1])
def month(name):  # ms a month from the sixth year; odd years run without the clock on each system
    f = out / f"{name}.csv"
    rows = csv.DictReader(f.open()) if f.exists() else []
    v = [float(r["ms"]) / 12 for r in rows if r["name"] == "_wall" and int(r["year"]) >= 6 and int(r["year"]) % 2]
    return st.median(v) if v else float("nan")
def exit_of(name):
    f = out / f"{name}.exit"
    return f.read_text().strip() if f.exists() else "not run"
plain, people = (st.median([month(f"{a}-{i}") for i in (1, 2, 3)]) for a in ("plain", "people"))
print(f"\n19.2, the tick with the population on, ms a month: {people:.2f} where 35 is asked, {plain:.2f} without it:", "within" if people <= 35 else "OVER or not run")
print("21.2, people conserved over 100 years, checked every month: exit", exit_of("people-century"), "where 0 is asked")
print("21.1, births, lives, people and cities: the lines `met` and `missed` of figures above, exit", exit_of("figures"))
print("ADR 0257, the literature benchmark: exit", exit_of("literature"), "and the tiers of its result above")
PY
say done
