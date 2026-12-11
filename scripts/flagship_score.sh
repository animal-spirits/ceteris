#!/usr/bin/env bash
# Scores a flagship run directory (scripts/flagship.sh) against the bands pre-registered in
# reports/flagship-plan-2026-11-17.md section 2 (RFC 0350). Prints a Markdown table.
#   scripts/flagship_score.sh RUN_DIR
set -euo pipefail
run=${1:?usage: flagship_score.sh RUN_DIR}
# a missing log voids its moments rather than failing the score
{ cat "$run/h2.log" "$run/benchmark.log" "$run/radius.log" 2>/dev/null || true; } | awk '
# a printed NaN or inf reads as 0 in gawk and compares true in mawk: num flags it, the row fails
function num(s) { gsub(/[,;()]/, "", s); if (tolower(s) ~ /nan|inf/) nonfinite = 1; return s + 0 }
function row(id, name, band, value, ok) {
  if (bad[id]) ok = 0
  printf "| %s | %s | %s | %s | %s |\n", id, name, band, value, ok ? "pass" : "miss"
  if (!ok) miss++
}
function void(id, name, band) {
  printf "| %s | %s | %s | not printed | void |\n", id, name, band; voids++
}
# libtest on one thread prints the first output of a test after "test NAME ... " on its line
{ sub(/^test [^ ]+ \.\.\. /, "") }
/^hard Brexit: GBR/        { nonfinite = 0; hard = num($4); bad["F1"] = nonfinite; has_hard = 1 }
/^soft Brexit: GBR/        { nonfinite = 0; soft = num($4); bad["F2"] = nonfinite; has_soft = 1 }
/^border x1\.1: JPN/       { nonfinite = 0; jpn = num($4); eu = num($8); bad["F3"] = nonfinite; has_x11 = 1 }
/^H2 distance \(diagnostic/ { nonfinite = 0; h2 = num($6); bad["G1"] = nonfinite; has_h2 = 1 }
/^openness class group .*ratio/ { n_open++; nonfinite = 0; r = num($NF); if (nonfinite) bad["G2"] = 1; if (r < 1 / 1.5 || r > 1.5) open_out++
                             if (n_open == 1 || r < rmin) rmin = r; if (n_open == 1 || r > rmax) rmax = r }
/^ACR x1\.1 province: [0-9]+ countries,/ { nonfinite = 0; wrong = num($6); med = num($12); corr = num($NF)
                                           bad["G3"] = nonfinite; has_acr = 1 }
/^border x10:/             { x10 = $0 }
/^US-China 2018: USA/      { usa = $0; nonfinite = 0; w_usa = num($5); bad["usa"] = nonfinite; has_usa = 1 }
/^US-China 2018 USA terms/ { terms = $0; nonfinite = 0; tot = num($NF); bad["tot"] = nonfinite; has_tot = 1 }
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
  if (terms) print "- " terms
  # RFC 0372 D1 (ADR 0416), fixed before the run: a horizon mismatch when the third-country terms
  # of trade T reach the welfare plus the hand efficiency loss (+0.015%) within a factor of 2
  if (has_usa && has_tot) {
    need = w_usa + 0.00015
    class = bad["usa"] || bad["tot"] ? "not classified (a term is not finite)" \
          : (need > 0 && tot >= need / 2) ? "horizon mismatch (tier-2 ADR under ADR 0257, owner #200)" \
                                          : "accounting defect (bug issue, root-cause fix, rescore)"
    printf "- RFC 0372 D1: T %e, welfare + 0.015%% %e: %s\n", tot, need, class
  }
  if (ppml) print "- " ppml
  for (i = 1; i <= n_floor; i++) print "- " floors[i]
  if (radius) print "- " radius
  if (tick) print "- " tick
}'
