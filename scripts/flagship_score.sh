#!/usr/bin/env bash
# Scores a flagship run directory (scripts/flagship.sh) against the hard gates of spec 15.7 (RFC
# 0350), with the bands read from crates/ceteris-calibrate/bands.toml, or the file CETERIS_BANDS
# names (#1456). Prints a Markdown table.
#   scripts/flagship_score.sh RUN_DIR
set -euo pipefail
run=${1:?usage: flagship_score.sh RUN_DIR}
bands=${CETERIS_BANDS:-$(dirname "$0")/../crates/ceteris-calibrate/bands.toml}
[ -f "$bands" ] || { echo "no bands file $bands" >&2; exit 2; }
# a missing log voids its moments rather than failing the score
{ cat "$run/h2.log" "$run/benchmark.log" "$run/radius.log" 2>/dev/null || true; } | awk -v bf="$bands" '
# the bands file: one table per moment, `min` and `max` inclusive, `below` strict. The rule of
# ceteris_calibrate::bands (#1534): a table holds a string `name` and finite float bounds, at
# least one, and no other key; any line this reader cannot parse stops the score.
function bands_error(msg) { print "bands file " bf ": " msg > "/dev/stderr"; bands_bad = 1; exit 2 }
FILENAME == bf {
  line = $0; sub(/^[ \t]+/, "", line); sub(/[ \t]+$/, "", line)
  if (line == "" || line ~ /^#/) next
  if (match(line, /^\[[A-Za-z0-9_-]+\]/)) {
    if (substr(line, RLENGTH + 1) !~ /^[ \t]*(#.*)?$/) bands_error("unparsed line: " $0)
    id = substr(line, 2, RLENGTH - 2)
    if (id in ids) bands_error("table " id " twice")
    ids[id] = 1; next
  }
  if (!match(line, /^[A-Za-z0-9_-]+[ \t]*=[ \t]*/)) bands_error("unparsed line: " $0)
  val = substr(line, RLENGTH + 1); key = line; sub(/[ \t]*=.*/, "", key)
  if (id == "") bands_error("key " key " outside a table")
  if ((id, key) in seen) bands_error("key " id "." key " twice")
  seen[id, key] = 1
  if (key == "name") {
    if (val !~ /^"([^"]|\\")*"[ \t]*(#.*)?$/) bands_error(id ".name is not a basic string")
    next
  }
  if (key != "min" && key != "max" && key != "below") bands_error(id "." key " is not a band key")
  sub(/[ \t]*#.*$/, "", val)
  if (val !~ /^[-+]?(0|[1-9](_?[0-9])*)(\.[0-9](_?[0-9])*([eE][-+]?[0-9](_?[0-9])*)?|[eE][-+]?[0-9](_?[0-9])*)$/)
    bands_error(id "." key " is not a finite float")
  gsub(/_/, "", val)
  if (key == "min") lo[id] = val + 0
  else if (key == "max") hi[id] = val + 0
  else lt[id] = val + 0
  next
}
function in_band(id, v) {
  return (!(id in lo) || v >= lo[id]) && (!(id in hi) || v <= hi[id]) && (!(id in lt) || v < lt[id])
}
# the band as text, its bounds times scale with unit after each
function band(id, scale, unit,   s) {
  if ((id in lo) && (id in hi)) s = sprintf("[%.4g%s, %.4g%s]", lo[id] * scale, unit, hi[id] * scale, unit)
  else if (id in lo) s = sprintf(">= %.4g%s", lo[id] * scale, unit)
  else if (id in hi) s = sprintf("<= %.4g%s", hi[id] * scale, unit)
  if (id in lt) s = (s == "" ? "" : s ", ") sprintf("< %.4g%s", lt[id] * scale, unit)
  return s
}
# a printed NaN or inf reads as 0 in gawk and compares true in mawk: num flags it, the row fails
function num(s) { gsub(/[,;()]/, "", s); if (tolower(s) ~ /nan|inf/) nonfinite = 1; return s + 0 }
# the number after label in line s, or "" when the label is absent
function after(s, label,   t, i) {
  if (!(i = index(s, label))) return ""
  t = substr(s, i + length(label)); sub(/^ +/, "", t); sub(/[ ,;(].*/, "", t)
  return t
}
function row(id, name, bnd, value, ok) {
  if (bad[id]) ok = 0
  printf "| %s | %s | %s | %s | %s |\n", id, name, bnd, value, (ok ? "pass" : "miss")
  if (!ok) miss++
  scored++
}
function void(id, name, bnd, why) {
  printf "| %s | %s | %s | %s | void |\n", id, name, bnd, (why == "" ? "not printed" : why); voids++
  scored++
}
# libtest on one thread prints the first output of a test after "test NAME ... " on its line
{ sub(/^test [^ ]+ \.\.\. /, "") }
/^hard Brexit: GBR/        { nonfinite = 0; hard = num($4); bad["F1"] = nonfinite; has_hard = 1 }
/^soft Brexit: GBR/        { nonfinite = 0; soft = num($4); bad["F2"] = nonfinite; has_soft = 1 }
/^border x1\.1: JPN/       { nonfinite = 0; jpn = num(after($0, "JPN")); eu = num(after($0, "EU27")); bad["F3"] = nonfinite; has_x11 = 1 }
/^H2 distance \(diagnostic/ { nonfinite = 0; h2 = num($6); bad["G1"] = nonfinite; has_h2 = 1 }
/^openness class group .*ratio/ { n_open++; nonfinite = 0; r = num($NF); if (nonfinite) bad["G2"] = 1; if (!in_band("G2", r)) open_out++
                             if (n_open == 1 || r < rmin) rmin = r; if (n_open == 1 || r > rmax) rmax = r }
/^ACR x1\.1 province: [0-9]+ countries,/ { nonfinite = 0; wrong = num($6); med = num($12); corr = num($NF)
                                           bad["G3"] = nonfinite; has_acr = 1 }
# a run that panicked or stopped prints no tick count: it did not survive
/^border x10:/             { has_x10 = 1; nonfinite = 0; x10_ticks = ($4 == "ticks,") ? num($3) : 0
                             t = after($0, "index max"); x10_index = t == "" ? "" : num(t)
                             t = after($0, "welfare / ACR median"); x10_w = t == "" ? "" : num(t)
                             bad["x10"] = nonfinite; x10_err = x10_ticks ? "" : substr($0, 13); gsub(/\|/, "\\|", x10_err) }
/^base scorable x10:/      { x10_base = $4 ~ /^Ok/ }
/^US-China 2018: USA/      { nonfinite = 0; w_usa = num($5); t = after($0, "border pass-through")
                             pass = t == "" ? "" : num(t); bad["USC"] = nonfinite; bad["usa"] = nonfinite; has_usa = 1 }
# RFC 0532: welfare and its two components per unit of the case Harberger scale H
/^US-China 2018 per H/     { nonfinite = 0; per_w = num(after($0, "welfare")); per_loss = num(after($0, "buyer loss"))
                             per_rev = num(after($0, "revenue")); bad["per_h"] = nonfinite; has_per_h = 1 }
/^US-China 2018 USA terms/ { terms = $0; nonfinite = 0; tot = num($NF); bad["tot"] = nonfinite; has_tot = 1 }
/^PPML theta spread/       { nonfinite = 0; spread = num($4); bad["PPML"] = nonfinite; has_ppml = 1 }
/^base scorable:/          { base = $0 }
/^shock floor/             { floors[++n_floor] = $0 }
/^stability radius:/       { radius = $0 }
/^  tick length:/           { tick = substr($0, 3) }
END {
  if (bands_bad) exit 2
  for (i in ids) if (!((i in lo) || (i in hi) || (i in lt))) {
    print "bands file " bf ": " i " has no bound" > "/dev/stderr"; exit 2
  }
  split("F1 F2 F3 G1 G2 G3_wrong_sign G3_median G3_correlation x10_ticks x10_index x10_welfare_acr us_china_pass_through us_china_welfare us_china_buyer_loss us_china_revenue theta_spread short_run_elasticity long_over_short", need, " ")
  for (k in need) if (!((need[k] in lo) || (need[k] in hi) || (need[k] in lt))) {
    print "bands file " bf ": no band " need[k] > "/dev/stderr"; exit 2
  }
  print "| # | Moment | Band | Result | Verdict |"
  print "|---|---|---|---|---|"
  b = band("F1", 100, "%")
  if (has_hard) row("F1", "Hard Brexit, UK welfare", b, sprintf("%.3f%%", 100 * hard), in_band("F1", hard))
  else void("F1", "Hard Brexit, UK welfare", b)
  b = band("F2", 100, "%")
  if (has_soft) row("F2", "Soft Brexit, UK welfare", b, sprintf("%.3f%%", 100 * soft), in_band("F2", soft))
  else void("F2", "Soft Brexit, UK welfare", b)
  b = band("F3", 100, "%") ", both"
  if (has_x11) row("F3", "EU27 and Japan welfare, border x1.1", b, sprintf("JPN %.3f%%, EU27 %.3f%%", 100 * jpn, 100 * eu), in_band("F3", jpn) && in_band("F3", eu))
  else void("F3", "EU27 and Japan welfare, border x1.1", b)
  b = band("G1", 1, "")
  if (has_h2) row("G1", "H2 distance elasticity", b, sprintf("%.4f", h2), in_band("G1", h2))
  else void("G1", "H2 distance elasticity", b)
  b = band("G2", 1, "") ", every class"
  if (n_open) row("G2", "Openness per class vs ICIO", b, sprintf("%.3f to %.3f, %d of %d outside", rmin, rmax, open_out, n_open), open_out == 0)
  else void("G2", "Openness per class vs ICIO", b)
  b = "wrong sign " band("G3_wrong_sign", 1, "") ", median " band("G3_median", 1, "") ", corr " band("G3_correlation", 1, "")
  if (has_acr) row("G3", "ACR-IO, border x1.1", b, sprintf("%d wrong, median %.3f, corr %.3f", wrong, med, corr), in_band("G3_wrong_sign", wrong) && in_band("G3_median", med) && in_band("G3_correlation", corr))
  else void("G3", "ACR-IO, border x1.1", b)
  # ADRs 0765, 0766: the welfare test is against the base at the same tick, scored only when that
  # base is stationary
  b = "ticks " band("x10_ticks", 1, "") ", index " band("x10_index", 1, "") ", welfare / ACR " band("x10_welfare_acr", 1, "")
  if (!has_x10) void("x10", "Border x10", b)
  else if (x10_err != "") row("x10", "Border x10", b, "did not survive: " x10_err, 0)
  else if (x10_index == "" || x10_w == "") void("x10", "Border x10", b, sprintf("%d ticks; index or welfare not printed", x10_ticks))
  else if (!x10_base) void("x10", "Border x10", b, sprintf("%d ticks; base not stationary or not printed", x10_ticks))
  else row("x10", "Border x10", b, sprintf("%d ticks, index %.4f, welfare / ACR %.3f", x10_ticks, x10_index, x10_w),
           in_band("x10_ticks", x10_ticks) && in_band("x10_index", x10_index) && in_band("x10_welfare_acr", x10_w))
  b = "pass-through " band("us_china_pass_through", 1, "") "; per H: US welfare " band("us_china_welfare", 1, "") \
      ", buyer loss " band("us_china_buyer_loss", 1, "") ", revenue " band("us_china_revenue", 1, "")
  if (!has_usa || pass == "") void("USC", "US-China 2018", b)
  else if (!has_per_h) void("USC", "US-China 2018", b, sprintf("pass-through %.3f; per H not printed", pass))
  else { bad["USC"] = bad["USC"] || bad["per_h"]
         row("USC", "US-China 2018", b, sprintf("pass-through %.3f; per H: US welfare %.3f, buyer loss %.3f, revenue %.3f", pass, per_w, per_loss, per_rev),
             in_band("us_china_pass_through", pass) && in_band("us_china_welfare", per_w) && in_band("us_china_buyer_loss", per_loss) && in_band("us_china_revenue", per_rev)) }
  b = band("theta_spread", 1, "")
  if (has_ppml) row("PPML", "PPML theta class spread", b, sprintf("%.3f", spread), in_band("theta_spread", spread))
  else void("PPML", "PPML theta class spread", b)
  # spec 15.7: a hard gate from the gate after #200; no flagship step measures it while S12 is off
  printf "| SR | Short-run trade elasticity, long over short | %s; long / short %s | not measured (#200) | not scored |\n", band("short_run_elasticity", 1, ""), band("long_over_short", 1, "")
  print ""
  if (voids) print "Verdict: VOID (" voids " of " scored " moment(s) not scorable; see the logs)"
  else if (miss) print "Verdict: MISS (" miss " of " scored " outside their bands)"
  else print "Verdict: PASS (all " scored " in band)"
  print ""
  print "Reported, not scored:"
  if (base) print "- " base
  if (terms) print "- " terms
  # RFC 0372 D1 (ADR 0416), fixed before the run: a horizon mismatch when the third-country terms
  # of trade T reach the welfare plus the hand efficiency loss (+0.015%) within a factor of 2
  if (has_usa && has_tot) {
    need_tot = w_usa + 0.00015
    class = bad["usa"] || bad["tot"] ? "not classified (a term is not finite)" \
          : (need_tot > 0 && tot >= need_tot / 2) ? "horizon mismatch (tier-2 ADR under ADR 0257, owner #200)" \
                                                  : "accounting defect (bug issue, root-cause fix, rescore)"
    printf "- RFC 0372 D1: T %e, welfare + 0.015%% %e: %s\n", tot, need_tot, class
  }
  for (i = 1; i <= n_floor; i++) print "- " floors[i]
  if (radius) print "- " radius
  if (tick) print "- " tick
}' "$bands" -
