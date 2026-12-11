# When the flows do not identify a class's distance coefficient

Date: 2026-12-11. Issue: #1211 (found while fixing #973). Main 42d0ca5. Decisions: RFC 0462.

## Question

The epsilon class fit (ADR 0415) matches each theta class's model distance coefficient to the
data's. Both are PPML on pair flows with exporter and importer effects, ln distw and contiguity
(`Gravity::coefficient`). On the #973 case, class 4's coefficient was set by pair flows of 1e-11
to 1e-30 against flows of 2e7 at home. The fit then ended in "class 4's distance coefficient is
still above the data's", which reads as a model that cannot reach the data. Where does the
scaling's resolution sit, how should a class whose coefficient rests below it be named, and does
any case we run come near it?

## Findings

1. **What identifies the coefficient.** In a log-linear mean exp(beta ln d + e_a + m_b), beta is
   identified only if ln d has a residual on the country effects (and contiguity) over the rows
   the fit uses. Rows of an exporter or importer whose flows are all zero have effects at minus
   infinity and carry no information; PPML drops them (Correia, Guimaraes and Zylkin 2019, the
   separation that `ppml::active` already applies). This is a rank condition on the design, the
   same for OLS and PPML. Our IRLS steps solve with a pseudo-inverse, so a rank-deficient design
   returns the minimum-norm coefficient without an error.
2. **Where the resolution sits.** A flow v with total + v == total in IEEE 754 double arithmetic
   adds nothing to the class's international total, the sum its coefficient is matched on:
   against that total it is below what a double resolves. Such a flow is zero for
   identification. The test needs no tuned constant: it is the half-ulp of the
   class's international total (2.3e-10 at a total of 2.6e6). The rank test then takes the form of
   `numpy.linalg.matrix_rank`'s tolerance, a size times machine epsilon, though numpy scales by
   the largest singular value and the larger dimension: here the residual norm, relative to the
   regressor's norm about its mean, must exceed the row count times machine epsilon.
3. **The #973 case.** At nu 9.9 class 4's flows a double resolves are two pairs of one exporter.
   After separation, 2 rows remain, with 1 exporter and 2 importer effects. The importer effects
   absorb ln distw exactly (residual 0). The data in that test are the model's at nu 9.9, so the
   data's own coefficient is not identified either.
4. **The test fixture's class 4 was never identified.** At ordinary nu, class 4 trades among
   three countries: 6 ordered pairs, all resolved. A symmetric distance on three countries is
   always e_a + e_b + k (three pairs, three unknowns), so the country effects absorb it (residual
   exactly 0). The coefficient the fixture tests matched was the pseudo-inverse's minimum-norm
   value. Model and data computed it the same way, so the tests "recovered" class 4's scale from a
   number the flows do not determine. Classes 0 and 2 rest on 12 pairs of 4 countries (residual
   0.559), and classes 1 and 3 on 9 pairs of 3 exporters and 4 importers (0.482).
5. **What to do with an unidentified class.**
   - Stopping the fit stops all 12 fixture tests on class 4.
   - Holding the class at the trial's s_c treats it as a class without goods. The fixture tests
     then pass except where they asserted class 4's truth at another epsilon (2 tests); the #973
     case fits, with classes 1 to 3 at the truth times 0.4 / 0.8 within 1.7e-6.
   - Applying the check at every probe of the class's Brent and Newton searches would stop
     searches whose bracket ends sit on a share's floor (the held groups of #973). Applying it
     where a value is accepted, at the root and at the bracket's top, judges what the fit
     reports.
6. **Packs.** The CI pack runs `--no-epsilon-fit`, so no class fit runs there. The full pack has
   242 countries, and its fit's progress now prints each class's identification (pairs,
   exporters, importers, flow share, residual) for the data and at each root. The next full-pack
   fit (Mac) reports how far each class sits from the line. The model-side check stops a
   full-pack fit only where its root's coefficient is not identified, which is a value the fit
   should not report.

## Answer

- Count a flow the class's total cannot carry (total + v == total) as zero, and test the
  coefficient's rank on the rows left.
- A data coefficient that is not identified gives the class no target: the class keeps the
  trial's s_c and is named in the progress.
- A model coefficient that is not identified where the fit accepts a value (a class's root, or
  the bracket's top on a miss) is a named error. The miss at the top keeps its old message when
  the coefficient is identified.
- Two fixture tests set class 4's truth where the kept s_c is the truth, since their old oracle
  asserted a value the flows do not determine. The #973 test now asserts the fit and the named
  class.

## Effect elsewhere

- No change for an identified class: the class fit's values and messages are unchanged.
- Progress lines gain the identification each value rests on.
