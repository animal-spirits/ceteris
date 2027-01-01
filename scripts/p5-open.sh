#!/usr/bin/env bash
# What the full pack has to say on open questions of P5a, P5b and P9, after the P4 gate's run:
# 1. swings: a month with banks on fewer threads than there are cores, since some cores may be slow ones (#1942), and each step of the
#    month on one thread beside its baseline (#2200). Then 32 calm runs of 20 years with the gate's settings and with the defaults, whose
#    inflation may not be less even than the record's, and South Korea and Iraq every quarter in member 3, where South Korea's was (#2199).
# 2. s24 (#1025, ADR 0580): the rule by which a firm stops only for the inputs that it can't do without, on and off: the Brexit, tariff and
#    border cases scored against spec 15.7, and borders ten times dearer for 1,200 months.
# It asserts nothing and gives no verdict. A few hours on a Mac with 14 cores; the first hour is timings, and wants a quiet machine.
#
#   mkdir -p ~/ceteris-logs/p5-open; WT=<clean worktree at the commit> PACK=<full pack, calibrated> \
#     nohup caffeinate -imsu bash scripts/p5-open.sh > ~/ceteris-logs/p5-open/run.log 2>&1 &
#
# ONLY="swings" runs some of: swings s24. FOLLOW names other countries, for the small pack, and H2 the h2.log of the pack's flagship run,
# for the one case that is scored from it. Reads PACK. Writes logs to new folders in ~/ceteris-logs and WT's build, changes one line of
# two source files in WT for the rule and puts them back at the end. Downloads, pushes, commits and deletes nothing and blesses no golden.
# The timings pause this machine's CI runners while they last (scripts/bench_quiet.sh). A failed step doesn't stop the others.
set -uo pipefail
WT=${WT:?path of a clean worktree} PACK=${PACK:?path of the full pack} MEMBERS=${MEMBERS:-32} TICKS=${TICKS:-1200}
OUT=${OUT:-$HOME/ceteris-logs/p5-open/$(date +%m%d-%H%M%S)}
mkdir -p "$OUT"
. "$WT/scripts/gate_lib.sh"
wants() { case " ${ONLY:-swings s24} " in *" $1 "*) ;; *) false ;; esac; }
cd "$WT" || exit 1
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $WT"
[ -f "$PACK/econ_calib.arrow" ] || stop "$PACK is not calibrated"
say "code $(git log -1 --format='%H %s')"
export RUST_BACKTRACE=1 CETERIS_REQUIRE_DATA=1 CETERIS_PACK=$PACK
report() { local p=$1; shift; cd crates/ceteris-calibrate && exec "$OUT/$p" --nocapture "$@"; }

if wants swings; then
  step build cargo test --release --no-run -p ceteris-calibrate --test member_report || stop "$(tail -n 5 "$OUT/build.log")"
  built build tests/member_report.rs member_report
  step swings env ONLY="cores regress swings" OUT="$OUT/swings" PACK="$PACK" MEMBERS="$MEMBERS" bash scripts/p5-gate.sh
  MEMBERS=3 COUNTRY=${FOLLOW:-KOR,IRQ} step korea report member_report --ignored the_country_whose_prices_run_away
fi

if wants s24; then
  PARAMS=crates/ceteris-econ/src/params.rs READ=crates/ceteris-econ-io/src/calibration.rs
  trap 'git -C "$WT" checkout --quiet -- $PARAMS $READ' EXIT
  trap 'exit 1' INT TERM
  # no input is short in the calibration, so it doesn't depend on the rule: its digest is read with the rule off
  python3 - "$READ" <<'PY' || stop "$READ was not changed"
import pathlib, sys
f = pathlib.Path(sys.argv[1]); s = f.read_text()
a = "static_digest(self, &EconParams::default(), trade)"
if s.count(a) != 1: sys.exit(1)
f.write_text(s.replace(a, "static_digest(self, &EconParams { critical_inputs: false, ..EconParams::default() }, trade)"))
PY
  for mode in false true; do
    python3 - "$PARAMS" "$mode" <<'PY' || stop "$PARAMS was not changed"
import pathlib, re, sys
f = pathlib.Path(sys.argv[1]); s, n = re.subn(r"(?m)^( +critical_inputs: )(true|false),", r"\g<1>" + sys.argv[2] + ",", f.read_text())
if n != 1: sys.exit(1)
f.write_text(s)
PY
    step "build-$mode" cargo test --release --no-run -p ceteris-calibrate --test benchmark --test border_report || { tail "$OUT/build-$mode.log"; break; }
    for t in benchmark border_report; do built "build-$mode" "tests/$t.rs" "$t-$mode"; done
    CETERIS_PRICE_ANCHOR=off step "benchmark-$mode" report "benchmark-$mode" --include-ignored
    mkdir -p "$OUT/score-$mode"
    cp "$OUT/benchmark-$mode.log" "$OUT/score-$mode/benchmark.log"
    [ -z "${H2:-}" ] || cp "$H2" "$OUT/score-$mode/h2.log"
    scripts/flagship_score.sh "$OUT/score-$mode" > "$OUT/score-$mode.md" 2>&1
    BORDER=10 TICKS=$TICKS step "border-$mode" report "border_report-$mode" --ignored
  done
fi

[ ! -f "$OUT/swings.log" ] || { echo "== swings"; grep -E "^member|runs of|^(inflation|growth|policy)|^banks, ms|^[0-9]+:.*median|^goods_pack/" "$OUT/swings.log" | cut -c1-200; }
# each quarter's levels, and the goods of the provinces at four year ends
[ ! -f "$OUT/korea.log" ] || { echo "== korea"; awk '/^m[0-9]+ [0-9]+:/ { full = index(" 120 132 144 156 ", " " $2 + 0 " ") } /^m[0-9]|^  level/ || full' "$OUT/korea.log" | cut -c1-200; }
for mode in false true; do
  [ ! -f "$OUT/score-$mode.md" ] || { echo "== S24 $mode"; cat "$OUT/score-$mode.md"; }
  [ ! -f "$OUT/border-$mode.log" ] || grep -E "^(on|off)[: ]" "$OUT/border-$mode.log" | tail -n 16
done
for f in "$OUT"/*.exit; do echo "$(basename "$f" .exit) $(cat "$f")"; done
say done
