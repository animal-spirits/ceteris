#!/usr/bin/env bash
# Scores a flagship run directory (scripts/flagship.sh) against the bands pre-registered in
# reports/flagship-plan-2026-11-17.md section 2 (RFC 0350). Prints a Markdown table.
#   scripts/flagship_score.sh RUN_DIR
set -euo pipefail
run=${1:?usage: flagship_score.sh RUN_DIR}
cat "$run/h2.log" "$run/benchmark.log" "$run/radius.log" 2>/dev/null | awk '
function num(s) { gsub(/[,;()]/, "", s); return s + 0 }
function row(id, name, band, value, ok) {
  printf "| %s | %s | %s | %s | %s |\n", id, name, band, value, ok ? "pass" : "miss"
  if (!ok) miss++
}
function void(id, name, band) {
  printf "| %s | %s | %s | not printed | void |\n", id, name, band; voids++
}
/^hard Brexit: GBR/        { hard = num($4); has_hard = 1 }
/^soft Brexit: GBR/        { soft = num($4); has_soft = 1 }
/^border x1\.1: JPN/       { jpn = num($4); eu = num($8); has_x11 = 1 }
/^H2 distance \(diagnostic/ { h2 = num($6); has_h2 = 1 }
/^openness .*ratio/        { n_open++; r = num($NF); if (r < 1 / 1.5 || r > 1.5) open_out++
                             if (n_open == 1 || r < rmin) rmin = r; if (n_open == 1 || r > rmax) rmax = r }
/^ACR x1\.1 province:/     { wrong = num($6); med = num($12); corr = num($NF); has_acr = 1 }
/^border x10:/             { x10 = $0 }
/^US-China 2018: USA/      { usa = $0 }
/^PPML theta spread/       { ppml = $0 }
/^base scorable:/          { base = $0 }
/^shock floor/             { floors[++n_floor] = $0 }
/^stability radius:/       { radius = $0 }
/^  tick length:/           { tick = substr($0, 3) }
END {
  print "| # | Moment | Band | Result | Verdict |"
  print "|---|---|---|---|---|"
  if (has_hard) row("F1", "Hard Brexit, UK welfare", "[-4.0%, -1.33%]", sprintf("%.3f%%", 100 * hard), hard >= -0.04 && hard <= -0.0133)
  else void("F1", "Hard Brexit, UK welfare", "[-4.0%, -1.33%]")
  if (has_soft) row("F2", "Soft Brexit, UK welfare", "[-2.0%, -0.67%]", sprintf("%.3f%%", 100 * soft), soft >= -0.02 && soft <= -0.0067)
  else void("F2", "Soft Brexit, UK welfare", "[-2.0%, -0.67%]")
  if (has_x11) row("F3", "EU27 and Japan welfare, border x1.1", "negative, both", sprintf("JPN %.3f%%, EU27 %.3f%%", 100 * jpn, 100 * eu), jpn < 0 && eu < 0)
  else void("F3", "EU27 and Japan welfare, border x1.1", "negative, both")
  if (has_h2) row("G1", "H2 distance elasticity", "[-1.1, -0.7]", sprintf("%.4f", h2), h2 >= -1.1 && h2 <= -0.7)
  else void("G1", "H2 distance elasticity", "[-1.1, -0.7]")
  if (n_open) row("G2", "Openness per class vs ICIO", "[0.667, 1.5], every class", sprintf("%.3f to %.3f, %d of %d outside", rmin, rmax, open_out, n_open), open_out == 0)
  else void("G2", "Openness per class vs ICIO", "[0.667, 1.5], every class")
  if (has_acr) row("G3", "ACR-IO, border x1.1", "0 wrong sign, median [0.8, 1.25], corr >= 0.9", sprintf("%d wrong, median %.3f, corr %.3f", wrong, med, corr), wrong == 0 && med >= 0.8 && med <= 1.25 && corr >= 0.9)
  else void("G3", "ACR-IO, border x1.1", "0 wrong sign, median [0.8, 1.25], corr >= 0.9")
  print ""
  if (voids) print "Verdict: VOID (" voids " moment(s) not printed; see the logs)"
  else if (miss) print "Verdict: MISS (" miss " of 6 outside their bands)"
  else print "Verdict: PASS (all six in band)"
  print ""
  print "Reported, not scored:"
  if (base) print "- " base
  if (x10) print "- " x10
  if (usa) print "- " usa
  if (ppml) print "- " ppml
  for (i = 1; i <= n_floor; i++) print "- " floors[i]
  if (radius) print "- " radius
  if (tick) print "- " tick
}'
