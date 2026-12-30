#!/usr/bin/env bash
# Every line of the P5a gate and the timing of P5b on one commit, on the full pack (specs/p5/PLAN.md, spec 19.2 and 21.2). About seven
# hours on a Mac with 14 cores. Each line runs with the gate's settings and, where a run can go without them, with the defaults:
# households that spend what they have (no section.consumption) and suppliers that change at once. The limits stand in `verdicts`
# below, as they stood before the run. The verdict is the owner's; this only prints which lines are within their limits.
#
#   mkdir -p ~/ceteris-logs/p5-gate; WT=<clean worktree at the commit> PACK=<full pack, calibrated> \
#     nohup caffeinate -imsu bash scripts/p5-gate.sh > ~/ceteris-logs/p5-gate/run.log 2>&1 &
#
# ONLY="speed books" runs some of: books couplings rate pegs swings border speed flat regress. Timings come first, and the machine should
# be left alone for them, about two hours. Reads PACK. Writes logs to a new folder in ~/ceteris-logs/p5-gate and WT's build, pauses this
# machine's CI runners during the benchmarks (scripts/bench_quiet.sh) and puts back the two report files that they change in WT. Pushes,
# commits, deletes and downloads nothing and blesses no golden. A failed step doesn't stop the others.
set -uo pipefail
WT=${WT:?path of a clean worktree} PACK=${PACK:?path of the full pack}
YEARS=${YEARS:-20} MEMBERS=${MEMBERS:-32} TICKS=${TICKS:-1200} FLAT_YEARS=${FLAT_YEARS:-100}
OUT=${OUT:-$HOME/ceteris-logs/p5-gate/$(date +%m%d-%H%M%S)}
mkdir -p "$OUT"
say() { echo "$(date -u +%H:%M:%SZ) $1"; }
stop() { say "stopped: $1"; exit 1; }
wants() { case " ${ONLY:-books couplings rate pegs swings border speed flat regress} " in *" $1 "*) ;; *) false ;; esac; }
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

cd "$WT" || exit 1
[ -f "$PACK/econ_calib.arrow" ] || stop "$PACK is not calibrated"
[ -z "$(git status --porcelain --untracked-files=no)" ] || stop "uncommitted changes in $WT"
[ -f crates/ceteris-core/src/awake.rs ] || stop "$WT is older than #1976"
trap 'git -C "$WT" checkout --quiet -- tests/perf/flatness.md tests/perf/history.csv' EXIT
say "code $(git log -1 --format='%H %s')"
say "calibration $(python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest()[:16])' "$PACK/econ_calib.arrow")"

export RUST_BACKTRACE=1 CETERIS_REQUIRE_DATA=1 CETERIS_PACK=$PACK
CORES=$(getconf _NPROCESSORS_ONLN)
MONEY=section.monetary,section.currencies,section.fx,section.capital,section.investment_rule,section.local_refill,section.full_cost,section.consumption
BANKS=$MONEY,section.banks,section.housing,section.payouts,section.dear_money,section.risk_appetite,section.fiscal
DEFAULTS="FAST_TRADE=1 POLICY_SHOCK_EXTRA=-section.consumption,-section.dear_money SWINGS_EXTRA=-section.consumption,-section.dear_money"

step build cargo test --release --no-run -p ceteris-calibrate --test sfc_ci --test policy_shock_ci --test border_report --test swings_report \
  --test member_report || { tail "$OUT/build.log"; stop "build failed"; }
step build-bench cargo bench --no-run -p ceteris-econ --bench flatness --bench goods --bench econ --bench trade \
  || { tail "$OUT/build-bench.log"; stop "build failed"; }
# The program that the build step NAME made for SOURCE, copied: cargo would build again before each run and heat the cores
built() { cp "$(sed -n "s|.*Executable $2 (\(.*\)).*|\1|p" "$OUT/$1.log" | tail -n 1)" "$OUT/$3" || stop "no program $3"; }
for t in sfc_ci policy_shock_ci border_report swings_report member_report; do built build "tests/$t.rs" "$t"; done
built build-bench benches/flatness.rs flatness
# report PROGRAM ARGUMENTS...: a test of ceteris-calibrate, run where cargo runs it
report() { local p=$1; shift; cd crates/ceteris-calibrate && exec "$OUT/$p" --nocapture "$@"; }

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
# criterion NAME THREADS BENCH [FILTER]: the medians in ms
criterion() {
  local name=$1 threads=$2; shift 2
  touch "$OUT/$name.start"
  RAYON_NUM_THREADS=$threads step "$name" scripts/bench_quiet.sh -f ceteris-econ "$@"
  python3 - "$OUT/$name.start" "$OUT/$name.json" "$TARGET" <<'PY'
import json, pathlib, sys
start, out = pathlib.Path(sys.argv[1]).stat().st_mtime, {}
for b in pathlib.Path(sys.argv[3], "criterion").glob("**/new/benchmark.json"):
    if b.stat().st_mtime >= start:
        est = json.loads((b.parent / "estimates.json").read_text())
        out[json.loads(b.read_text())["full_id"]] = est["median"]["point_estimate"] / 1e6
pathlib.Path(sys.argv[2]).write_text(json.dumps(out, indent=1, sort_keys=True))
PY
}
TARGET=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])') \
  || stop "cargo metadata failed"

if wants speed; then
  for i in 1 2 3; do
    flat "plain-$i" "$YEARS" "$CORES" ""
    flat "money-$i" "$YEARS" "$CORES" "$MONEY"
    flat "banks-$i" "$YEARS" "$CORES" "$BANKS"
  done
  for n in 1 6 10; do flat "banks-t$n" 6 "$n" "$BANKS"; done
fi
if wants flat; then flat flat-money "$FLAT_YEARS" 1 "$MONEY"; fi
if wants regress; then
  criterion goods-1 1 goods
  criterion goods-all "$CORES" goods 'tick/'
fi
if wants books; then SFC_TICKS=$TICKS step books report sfc_ci; fi
if wants couplings; then step couplings cargo run -q -p ceteris-rows -- check; fi
if wants rate; then
  POLICY_SHOCK_K=$MEMBERS POLICY_SHOCK_GATE=both step rate report policy_shock_ci --ignored policy_rate
  POLICY_SHOCK_K=$MEMBERS POLICY_SHOCK_GATE=both step rate-defaults env $DEFAULTS bash -c 'cd crates/ceteris-calibrate && exec "$0" --nocapture --ignored policy_rate' "$OUT/policy_shock_ci"
fi
if wants pegs; then step pegs report member_report --ignored when_pegs_fall; fi
if wants border; then BORDER=10 step border report border_report --ignored; fi
if wants swings; then
  BANKS=1 step swings report swings_report --ignored
  BANKS=1 step swings-defaults env $DEFAULTS bash -c 'cd crates/ceteris-calibrate && exec "$0" --nocapture --ignored' "$OUT/swings_report"
fi

for f in rate rate-defaults swings swings-defaults border pegs; do
  [ ! -f "$OUT/$f.log" ] || { echo "== $f"; grep -vE '^(running|test |$)' "$OUT/$f.log" | cut -c1-400 | tail -n 90; }
done
python3 - "$OUT" "$MEMBERS" <<'PY'
import collections, csv, json, pathlib, re, statistics as st, sys
out, members = pathlib.Path(sys.argv[1]), int(sys.argv[2])
def text(name):
    f = out / f"{name}.log"
    return f.read_text(errors="replace") if f.exists() else ""
def spans(name, least=6):
    f, d = out / f"{name}.csv", collections.defaultdict(list)
    for r in csv.DictReader(f.open()) if f.exists() else []:
        if int(r["year"]) >= least:
            d[r["name"]].append((int(r["year"]), float(r["ms"]) / 12))
    return d
def mid(name, what, least=6):
    v = [x for _, x in spans(name, least).get(what, [])]
    return st.median(v) if v else 0.0
def month(name):  # odd years run without the clock on each system
    v = [x for y, x in spans(name).get("_wall", []) if y % 2]
    return st.median(v) if v else float("nan")
def over(arm, f):
    v = [f(f"{arm}-{i}") for i in (1, 2, 3) if (out / f"{arm}-{i}.csv").exists()]
    return st.median(v) if v else float("nan")

print("\nother work beside each timing, percent of one core, and the month without the clock, ms")
for f in sorted(out.glob("*.others")):
    v = [float(x) for x in f.read_text().split()]
    print(f.stem, f"{st.median(v):.0f}" if v else "-", f"{month(f.stem):.2f}" if spans(f.stem) else "-")
arms = ["plain", "money", "banks"]
print("\nms a month with the clock on, median of three runs\nsystem", *arms)
names = {n for a in arms for i in (1, 2, 3) for n in spans(f"{a}-{i}") if not n.startswith("_")}
for n in sorted(names, key=lambda n: -over("banks", lambda r: mid(r, n))):
    row = [over(a, lambda r: mid(r, n)) for a in arms]
    if max(row) >= 0.05:
        print(n, *(f"{x:.2f}" for x in row))
threads = [n for n in ("banks-t1", "banks-t6", "banks-t10") if (out / f"{n}.csv").exists()]
if threads:
    print("\nbanks, ms a month by threads:", *(f"{n[7:]}: {mid(n, 'tick', 3):.1f}" for n in threads))

lines = []
def verdict(line, asked, got, ok):
    lines.append((line, asked, got, "within" if ok else "OVER" if ok is False else "read it"))
nan = float("nan")
finance = ["monetary", "fx", "fiscal", "investment", "investment_order", "housing"]
if out.joinpath("books.exit").exists():
    n = text("books").count("states close every tick")
    verdict("1, and 21.2: every state's books close each month for 100 years", "3 configurations", f"{n} of 3", n == 3)
for arm, what in (("rate", "the gate's settings"), ("rate-defaults", "the defaults")):
    if text(arm):
        met = re.findall(r"item 2 met: (\w+)", text(arm))
        for gate, i in (("P5a", 0), ("P5b", 1)):
            verdict(f"2, a rise of the policy rate, {gate}, {what}", "every criterion", met[i] if i < len(met) else "stopped", i < len(met) and met[i] == "true")
if text("border"):
    for arm, what in (("on", "households that save, output targets, markdowns"), ("off", "the defaults, not asked")):
        m = re.search(rf"^{arm}: over the last .*? moved by ([\d.]+)%", text("border"), re.M)
        s = re.search(rf"^{arm} (\d+) stopped", text("border"), re.M)
        verdict(f"ADR 1131, borders ten times dearer, {what}", "0.42%", f"{m[1]}%" if m else f"stops in month {s[1]}" if s else "no line", bool(m) and float(m[1]) <= 0.42)
for arm, what in (("swings", "the gate's settings"), ("swings-defaults", "the defaults")):
    if text(arm):
        n = re.search(r"^(\d+) runs of", text(arm), re.M)
        beyond = len(set(re.findall(r"^member (\d+): \w+'s inflation beyond", text(arm), re.M)))
        n = int(n[1]) if n else 0
        verdict(f"#1848, calm runs, {what}", f"{members} finish, inflation below the record", f"{n} finish, {beyond} beyond the record", n == members and beyond == 0)
if out.joinpath("couplings.exit").exists():
    rc = out.joinpath("couplings.exit").read_text().strip()
    verdict("ADR 0080, every coupling has a test", "exit 0", f"exit {rc}", rc == "0")
verdict("ADR 0354, every switch has a default, a dated issue or goes", "specs/SWITCHES.md", "by hand", None)
for arm, gate in (("money", "P5a"), ("banks", "P5b")):
    if (out / f"{arm}-1.csv").exists():
        for what, asked, got in (
            ("a month", 35, over(arm, month)),
            ("a month with the clock on", 35, over(arm, lambda r: mid(r, "tick"))),
            ("finance", 8, over(arm, lambda r: sum(mid(r, n) for n in finance))),
            ("reprice", 2, over(arm, lambda r: mid(r, "reprice"))),
        ):
            verdict(f"19.2, {gate}, {what}", f"{asked} ms", f"{got:.2f} ms", got <= asked)
if (out / "flat-money.md").exists():
    m = re.search(r"CPU per tick.*?ratio ([\d.]+)", (out / "flat-money.md").read_text())
    verdict("G1, a month after 100 years over one at the start", "1.25", m[1] if m else "none", bool(m) and float(m[1]) <= 1.25)
if (out / "goods-1.json").exists():
    now = json.loads((out / "goods-1.json").read_text())
    base = {r["id"]: float(r["median_ms"]) for r in csv.DictReader(open("tests/perf/history.csv")) if r["commit"] == "342847b"}
    # labour's baseline of 2026-12-09 (ADR 0601, tests/perf/p3-gate.md)
    base |= {"goods_pack/labour/10": 31.2, "goods_pack/labour/20": 74.5, "goods_pack/labour/45": 307.5}
    keys = [f"goods_pack/{s}/{n}" for s in "deliver labour produce consume source clear dispatch reprice distribute".split() for n in (10, 20, 45)]
    print("\none thread, ms: system, baseline, now, ratio")
    for k in keys:
        print(k, f"{base[k]:.2f}", *(f"{x:.2f}" for x in (now.get(k, nan), now.get(k, nan) / base[k])))
    worst = max(keys, key=lambda k: now.get(k, float("inf")) / base[k])
    ratio = now.get(worst, float("inf")) / base[worst]
    verdict("21.2, no system more than 20% slower than its baseline", "1.20", f"{ratio:.2f} {worst}", ratio <= 1.2)
if (out / "goods-all.json").exists():
    got = json.loads((out / "goods-all.json").read_text()).get("goods_pack/tick/45", nan)
    verdict("19.2, a month with 45 goods", "160 ms", f"{got:.1f} ms", got <= 160)
print("\n| Line | Asked | Measured | |\n|---|---|---|---|")
for l in lines:
    print("| " + " | ".join(l) + " |")
PY
for f in "$OUT"/*.exit; do echo "$(basename "$f" .exit) $(cat "$f")"; done
say "done, $OUT"
