# Completeness gap audit, 30 November 2026

Question (Antonio, 2026-11-30): where are the gray and dark areas nobody has looked at, so the
project is complete? Snapshot of `main` at f12cd43. Read-only audit: nothing was rerun. Sources:
spec 1 to 27, `spec/rows.toml`, RFCs, `docs/research/`, `reports/`, `specs/`, the code under
`crates/` and `app/`, the 126 open issues and the work queue. Earlier audits are not repeated:
spec 26 (24 Oct), spec 27, the blind-spots page (28 Oct), the assumption audit (26 Oct),
`reports/delivery-risk-2026-11-13.md`, `reports/qol-features-2026-11-11.md`. This one asks what is
still dark today: promised but unscheduled, decided but unbuilt, or claimed but not testable.

Every decision below was taken on 2026-11-30 under Antonio's standing instruction of that day:
decide by evidence, the most long-term correct option, accepted now, without waiting for him.
Where a decision changes spec text, the issue's first step is the RFC that records it; the RFC
writes the decision down rather than asking again. Kernel freeze #629 holds: build items that add
kernels or wiring wait for it, and the queue marks them so.

Severity: **F** blocks the flagship or 1.0; **B** before 1.0; **L** later.

## The five that matter most

1. **Stability is fixed one collapse at a time (#776, F).** Thirteen RFCs and eleven studies fix
   specific collapses; one money unit flips the x10 result. Decided: one reusable diagnostic, the
   leading eigenvalue of the one-tick map at the calibrated state with its decomposition, reported
   beside every gate, plus a tick-length check.
2. **Predictive intervals will be too narrow (#779, F).** Ensemble spread comes only from prior
   draws: no business-cycle shocks and no data uncertainty, while P9 must show 90% coverage in
   [0.80, 0.97]. Decided: estimated AR(1) shock processes per country, as Poledna et al. (2023), and
   initial-condition draws where sources disagree, both behind a spike with a go/no-go number.
3. **The natural-experiment table cannot be run as written (#781, F).** Two of five episodes need
   deferred channels, two sit in the sealed window with no rule, and tariffs come in two groups.
   Decided: 1.0 tests China shock (state level), 2018 tariffs (aggregate) and the 2022 energy
   price shock; 2008 and COVID move to 1.x; sealed-window tapes are frozen before unsealing.
4. **Several validation claims are not tests (#777, #782, #783, #786, B).** The V2 stylized facts
   are fitted, built in or not computable; V5 has no protocol; the ODD does not exist; the 60
   free-parameter cap is not counted. Decided: rewrite V2 into target, test or not computable,
   write the V5 protocol and the ODD, and make the cap a failing check.
5. **The app cannot save (#787, #788, B).** No File menu, no autosave, and the scenario format
   carries no version. Decided: build ADR 0211 as decided, with a format version, unknown-field
   rejection and a read-only banner across versions.

## Model side

| # | Gap | Sev | Evidence | Decision | Issue |
|---|---|---|---|---|---|
| M1 | Collapses fixed case by case; no general stability check | F | RFCs 0093, 0106, 0112, 0263, 0266, 0267, 0338, 0339, 0341, 0342, 0367, 0368, 0371; x10 knife-edge 7 of 18; only a single-market Schur-Cohn table in `ceteris-calibrate/src/stability.rs` | Generalise the E3 power iteration (`reports/e3-stability-design-2026-11-30.md` Step 1) to the whole tick map for every gate switch set; tick-length check. Prior art: Blanchard and Kahn (1980); Gualdi et al. (2015) | #776 |
| M2 | V2 stylized facts are not independent tests | B | H2 fitted (`held_out.rs:1-3`); Okun, Phillips are targets (PREREGISTRATION 3); Engel built into PIGL; Pareto tails are inputs; Zipf not computable at province resolution | RFC rewrites V2: each row target, held-out test or not computable; add held-out income elasticities by good (Comin, Lashkari and Mestieri 2021). Prior art: Grimm et al. (2005) | #777 |
| M3 | Beveridge curve and job flows claimed with no vacancies in 1.0 | B | ADR 0177 moved to 1.x (RFC 0207); u* an ILOSTAT wedge (`labour.rs:26`); job-finding targets have no source | Keep matching deferred; remove from 1.0 claims in the same RFC; say so in pedia and ODD. Prior art: Shimer (2005) | #777 |
| M4 | One world-wide adaptive expectation; no survey check | B | `world.rs:1887-1895` vs spec 8 per currency area; P19 switching in no plan; trade SPEC:1168 cites a module that does not exist | Per-currency-area rule with P5a; gain checked against Philadelphia Fed and ECB SPF; switching only if ablation shows gain. Prior art: Coibion and Gorodnichenko (2015); Brock and Hommes (1997) | #778 |
| M5 | Ensemble spread from priors only; no shocks, no data uncertainty | F | RFC 0309 (tick draws no random numbers); spec 13 no AR(1); #244 price levels disagree 12.7% and 50.7% median | D1 AR(1) shocks estimated outside the sim under CRN (Poledna et al. 2023); D2 initial-condition draws (Leutbecher and Palmer 2008); spike first | #779 |
| M6 | Data assimilation promised, never planned | B | Spec 15.7; only the deferred RFC 0131 | Rolling-origin packs are the 1.0 assimilation; sequential filtering (Lux 2018) to 1.x by RFC | #780 |
| M7 | Natural-experiment table not feasible as written | F | PREREGISTRATION 7 empty; 2 tariff groups; COVID and 2022 in the sealed window; 2008 channels 0170, 0172, 0173 and COVID's 0169 deferred | China shock at state level, 2018 aggregate, 2022 energy price; 2008 and COVID to 1.x; tapes frozen before unsealing. Prior art: Adao, Arkolakis and Esposito (2019) | #781 |
| M8 | V5 face validity has no protocol | B | One row in spec 15.3 | Blinded real-or-model test (Schruben 1980) plus scripted review; recruiting reviewers is Antonio's step. Prior art: Sargent (2013) | #782 |
| M9 | ODD promised, unscheduled, absent | B | Spec 15.7; RFC 0219; no P9 task, no file | `docs/odd.md` (ODD 2020), checked against the system table | #783 |
| M10 | No benchmark against an established model | L | RFC 0135 deferred by RFC 0207; GTAP only cited | No new work before 1.0: the RFC 0350 welfare bands already compare against published quantitative-model results (Dhingra et al. 2017; Fajgelbaum et al. 2020) and BeforeIT.jl is the forecast benchmark (P9 C1). RFC 0135 stays 1.x; GTAP's database is commercial, so it is not a candidate | none |
| M11 | Stock-flow consistency checked in unit tests, not in the running tick | B | `sfc.rs` "not in the tick" (`specs/p5/PLAN.md:73`); who-to-whom matrix unbuilt | Covered by P5 Branch A in progress; keep; add the revaluation matrix check there (Godley and Lavoie 2007) | P5 Branch A |
| M12 | IO imputation for about 159 economies unvalidated | B | Only an aggregate rest-of-world check; 48 keep donor tables; GLORIA (ADR 0050) absent | Leave-country-out test on ICIO economies; GLORIA as validation-only source after licence check. Prior art: Lenzen et al. (2013) | #784 |
| M13 | Latest-vintage initial conditions against a real-time WEO benchmark | B | RFC 0238; #739 | Score both against first-release outcomes; real-time headline aggregates in origin packs where open (OECD revisions database, ALFRED). Prior art: Croushore (2011) | #785 |
| M14 | Free-parameter cap of 60 not counted | B | Spec 17: 93 rows, codes to P185, P53-P142 missing; no check | Complete the table with scalar-equivalent dof; `ceteris-rows check` fails above 60. Prior art: Fagiolo et al. (2019) | #786 |
| M15 | Primary and secondary income not endogenous in 1.0 | L | Remittances (RFC 0174) and FDI income (0041, 0201) deferred; current account on observed transfers (ADR 0100) | Keep the deferrals; label current-account and external-balance scores conditional, as ADR 0100 already does, and state it in the ODD | #783 |

## Game and product side

| # | Gap | Sev | Evidence | Decision | Issue |
|---|---|---|---|---|---|
| G1 | No save, open or autosave in the app | B | Only `halt.rs:46` writes; scenario only from `CETERIS_SCENARIO`; no File menu | File menu; scenario file is the save (ADR 0211); autosave ring of three. Prior art: Paradox autosaves, Factorio slots | #787 |
| G2 | Scenario format unversioned; no cross-version check | B | `scenario.rs:169`: no format field, unknown fields accepted, shipped scenarios `UNPINNED`; ADR 0211's N to N+1 test missing | RFC adds `format = N`, rejects unknown fields, moves the versioning policy into spec 23.3; read-only banner and Re-simulate as ADR 0211 decided | #788 |
| G3 | Settings not persisted | B | No config file; UI scale resets; `specs/app/SPEC.md:54-56` | One TOML in the OS config directory, outside every hash | #789 |
| G4 | Crash path partial | B | Only the sim thread is caught (`sim.rs:80-89`); no log file; bundle lacks scenario, pack hash, log tail | Process-wide panic hook and a rotating log, recorded on the existing issue | #578 |
| G5 | No About, Credits or export notices | B | `app.slint:62-87`; 138 attribution lines unshown; no NOTICE on exports (ADRs 0213, 0217) | Generated About and Credits from `sources.toml` and crate licences; export NOTICE with lineage | #790 |
| G6 | No user or developer guide | B | ADR 0219 unbuilt; CONTRIBUTING.md 10 lines; no `missing_docs` | One mdBook: user guide, methods, developer guide; built as a check | #791 |
| G7 | Localization not started | B | About 30 literals in `app.slint`; no Fluent, lint or pseudo-locale (ADR 0220) | Build ADR 0220's migration now, while the retrofit is small | #792 |
| G8 | Accessibility half built | B | High contrast undefined; no reduced motion; no 200% test; scale not persisted | Build ADR 0221 to WCAG 2.2 AA contrast; offscreen 200% test; label-coverage test | #793 |
| G9 | Supply chain: licences checked, vulnerabilities not | B | `deny.toml` has `[licenses]` only; `app/` never checked; no fuzz target despite SECURITY.md scope | Add advisories, bans, sources; check both workspaces; fuzz the scenario parser; workflow change proposed to Antonio | #794 |
| G10 | App PRs merge untested | B | `ci.yml:148-160`: app job on push to main, owner's Mac only | Linux PR job for app fmt, clippy, offscreen tests (proposal, `.github/` is owner-only) | #795 |
| G11 | Owner Mac is a single point of failure; recovery runbook missing | B | `docs/mac-recovery.md` cited three times, absent | Write it under #577 (needs owner machine facts) | #577 |
| G12 | Run cache never cleaned | B | Cache keyed by engine id; no budget or eviction (ADR 0212) | Build the budget; offer deletion of other engines' caches, never automatic | #796 |
| G13 | First run not wired | B | Setup screen's build callback has no handler; prebuilt pack not hosted | Already covered | #408, #576 |
| G14 | No per-edit undo | L | Spec 20, `commands.rs` | Not for 1.0: the edit log plus fork-from-any-tick already gives a reversible history; revisit with Steward mode (2.0) | none |
| G15 | #265 (fetch script) reads as conflicting with the in-app setup screen | B | RFC 0333 accepted later (ADR 0379) | Both stand: in-app prebuilt pack, script for research sources; release plan wording fixed under #791 | #265, #791 |
| G16 | Disputed borders layer unbuilt | B | No layer or claimant field (ADR 0222) | Build as decided from Natural Earth's disputed areas, neutral wording | #797 |
| G17 | Windows excluded from the app | L | ADR 0380 | Keep: decided with evidence (macOS and Linux for 1.0, Windows kept for the golden test) | none |
| G18 | No in-app help or feedback beyond the halt report | L | App menus | The pedia (#229) and the user guide (#791) cover help; feedback goes through the problem-report path (#578) | none |

## Checked and found covered

Telemetry (dropped for 1.0, ADR 0342); modding (all post-1.0, spec 23.3); macOS signing and Steam
(#228, #411); pack hosting (#576); backups (#577); secrets (#580); 16 GB run (#612); held-out
scorer (#246, #739, #740); SBI diagnostics (#754); services trade (RFC 0168); informality kernels
(wiring after the freeze).

## Order

Inside the freeze, now: #776, #777, #780, #781, #782, #783, #784, #785, #786, #788 (RFC),
#787, #789, #790, #791, #792, #793, #794, #796, #797. Spike and RFC now, build after the freeze:
#779, #778. Owner-side: #795 (workflow), #577 runbook facts, V5 reviewer recruitment.
