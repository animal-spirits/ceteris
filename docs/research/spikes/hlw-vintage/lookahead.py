"""How a look-ahead in HLW's start and parameters carries into the quarterly r* filter.
Study: docs/research/hlw-vintage-at-origins-2026-12-22.md (#1659). Run: python3 -I lookahead.py 300
(numpy only). Seeds: M2 2000 to 2000+reps-1, M3 3000 to 3000+reps-1. Units as in
../hlw-annual-mapping/agg.py: gap 100*log, rates and inflation annualized percent, g annualized
percent, y* steps g/4, r* = c g + z.

Parameter sets (published tables only, nothing estimated here):
  v2016: HLW (2017) Table 1, sample to 2016Q3, c fixed at 1 (FRBSF WP 2016-11, p. 23).
  v2019: HLW (2023) Table A1, the 2023 model on a sample ending 2019Q4 (SR 1063, p. 49).
  v2022: HLW (2023) Table 1, sample to 2022Q4, c estimated (FRBNY SR 1063, p. 26).
No table prints a_y1, a_y2 or b_pi: every set takes the HLW R-file values in Buncic (2021) Table 3
(2017 model), a_y1 shifted so a_y1 + a_y2 equals the table's sum. Stand-ins, labelled in the study.

M1 (exact, data-independent): the filter is affine in its start state with a slope that depends
only on the parameters and the start covariance, so the difference between two runs fed the same
data and started from different (r*0, g0) is prod((I - K_t H) F) times the start difference.
M2 (simulated): the r* paths of the v2019 (and v2016) and v2022 filters fed the same simulated data
from the same true start, each with its own steady-state covariance.
M3 (simulated): the one-sided r* at the end of 60 years of history filtered by each parameter set
on the same simulated data from the same start: the part of an r*0 difference due to the
parameters alone."""
import numpy as np, sys

BUNCIC = dict(US=(1.53991114, -0.59855575, 0.67083803), CA=(1.5161, -0.5669, 0.4991),
              EA=(1.6718, -0.7225, 0.6884))
T17 = dict(US=dict(say=0.942, ar=-0.071, by=0.079, c=1.0, s_gap=0.354, s_pi=0.791, s_ys=0.575, s_g=0.122, s_z=0.150),
           CA=dict(say=0.953, ar=-0.067, by=0.044, c=1.0, s_gap=0.353, s_pi=1.413, s_ys=0.631, s_g=0.129, s_z=0.131),
           EA=dict(say=0.948, ar=-0.036, by=0.065, c=1.0, s_gap=0.290, s_pi=1.001, s_ys=0.400, s_g=0.050, s_z=0.323))
T19 = dict(US=dict(say=0.941, ar=-0.067, by=0.076, c=1.198, s_gap=0.344, s_pi=0.794, s_ys=0.568, s_g=0.121, s_z=0.157),
           CA=dict(say=0.951, ar=-0.065, by=0.047, c=1.130, s_gap=0.395, s_pi=1.359, s_ys=0.581, s_g=0.121, s_z=0.096),
           EA=dict(say=0.950, ar=-0.037, by=0.062, c=0.816, s_gap=0.289, s_pi=0.972, s_ys=0.397, s_g=0.058, s_z=0.246))
T23 = dict(US=dict(say=0.936, ar=-0.079, by=0.073, c=1.128, s_gap=0.452, s_pi=0.787, s_ys=0.500, s_g=0.145, s_z=0.118),
           CA=dict(say=0.946, ar=-0.077, by=0.049, c=1.109, s_gap=0.579, s_pi=1.343, s_ys=0.448, s_g=0.109, s_z=0.085),
           EA=dict(say=0.945, ar=-0.037, by=0.088, c=0.953, s_gap=0.318, s_pi=0.965, s_ys=0.382, s_g=0.060, s_z=0.201))

def params(table, econ):
    t = table[econ]; a1, a2, bpi = BUNCIC[econ]
    p = {k: v for k, v in t.items() if k != 'say'}
    p.update(a1=a1 - (a1 + a2 - t['say']), a2=a2, bpi=bpi)
    return p

def system(p):
    n = 9
    F = np.zeros((n, n)); F[0, 0] = 1; F[0, 3] = 0.25; F[1, 0] = 1; F[2, 1] = 1
    F[3, 3] = 1; F[4, 3] = 1; F[5, 4] = 1; F[6, 6] = 1; F[7, 6] = 1; F[8, 7] = 1
    H = np.zeros((2, n)); h = p['ar']/2
    H[0, 0] = 1; H[0, 1] = -p['a1']; H[0, 2] = -p['a2']
    H[0, 4] = -h*p['c']; H[0, 7] = -h; H[0, 5] = -h*p['c']; H[0, 8] = -h
    H[1, 1] = -p['by']
    Q = np.zeros((n, n)); Q[0, 0] = p['s_ys']**2; Q[3, 3] = p['s_g']**2; Q[6, 6] = p['s_z']**2
    R = np.diag([p['s_gap']**2, p['s_pi']**2])
    return F, H, Q, R

def steady(p, quarters=4000):
    """Filtered covariance after a long run of updates (independent of the data)."""
    F, H, Q, R = system(p)
    P = np.diag([100.0, 100, 100, 4, 4, 4, 4, 4, 4])
    for _ in range(quarters):
        Pm = F @ P @ F.T + Q
        K = Pm @ H.T @ np.linalg.inv(H @ Pm @ H.T + R)
        P = Pm - K @ H @ Pm
    return P

def carry(p, dx0, P0, quarters=20):
    """r* difference after each quarterly update from a start difference dx0 (M1)."""
    F, H, Q, R = system(p)
    P = P0.copy(); dx = dx0.copy(); out = []
    for _ in range(quarters):
        Pm = F @ P @ F.T + Q
        K = Pm @ H.T @ np.linalg.inv(H @ Pm @ H.T + R)
        P = Pm - K @ H @ Pm
        dx = (np.eye(9) - K @ H) @ (F @ dx)
        out.append(p['c']*dx[3] + dx[6])
    return np.array(out)

def simulate(p, quarters, seed, rbank=None, s_i=0.5):
    """HLW's quarterly model with a bank on a fixed-intercept rule (as agg.py)."""
    rng = np.random.default_rng(seed)
    T = quarters + 8
    ys = np.zeros(T); g = np.full(T, 2.0); z = np.full(T, 2.0 - p['c']*2.0); gap = np.zeros(T)
    pi = np.full(T, 2.0); r = np.full(T, 2.0); rs = p['c']*g + z
    rb = 2.0 if rbank is None else rbank
    for t in range(4, T):
        g[t] = g[t-1] + p['s_g']*rng.standard_normal()
        z[t] = z[t-1] + p['s_z']*rng.standard_normal()
        ys[t] = ys[t-1] + g[t-1]/4 + p['s_ys']*rng.standard_normal()
        rs[t] = p['c']*g[t] + z[t]
        gap[t] = (p['a1']*gap[t-1] + p['a2']*gap[t-2]
                  + p['ar']/2*((r[t-1]-rs[t-1]) + (r[t-2]-rs[t-2])) + p['s_gap']*rng.standard_normal())
        pi[t] = (p['bpi']*pi[t-1] + (1-p['bpi'])*pi[t-4:t-1].mean() + p['by']*gap[t-1]
                 + p['s_pi']*rng.standard_normal())
        pe = pi[t-3:t+1].mean()
        i = rb + pe + 0.5*(pe-2.0) + 0.5*gap[t] + s_i*rng.standard_normal()
        r[t] = i - pe
    return dict(y=ys + gap, pi=pi, r=r, ys=ys, g=g, z=z, rs=rs)

def run_filter(p, d, t0, quarters, P0):
    """Start at the true y*, g and r* of quarter t0 (z0 = r*0 - c g0 in the filter's own c) and
    filter quarters t0+1 .. t0+quarters; returns the filtered r* after each update."""
    F, H, Q, R = system(p)
    ys, g, rs = d['ys'], d['g'], d['rs']
    x = np.array([ys[t0], ys[t0-1], ys[t0-2], g[t0], g[t0-1], g[t0-2],
                  rs[t0] - p['c']*g[t0], rs[t0-1] - p['c']*g[t0-1], rs[t0-2] - p['c']*g[t0-2]])
    P = P0.copy(); y, pi, r = d['y'], d['pi'], d['r']; h = p['ar']/2; out = []
    for t in range(t0+1, t0+1+quarters):
        x = F @ x; Pm = F @ P @ F.T + Q
        v = np.array([y[t] - p['a1']*y[t-1] - p['a2']*y[t-2] - h*(r[t-1] + r[t-2]),
                      pi[t] - p['bpi']*pi[t-1] - (1-p['bpi'])*pi[t-4:t-1].mean() - p['by']*y[t-1]])
        K = Pm @ H.T @ np.linalg.inv(H @ Pm @ H.T + R)
        x = x + K @ (v - H @ x); P = Pm - K @ H @ Pm
        out.append(p['c']*x[3] + x[6])
    return np.array(out)

def m1():
    print('M1: share of a start difference left in filtered r* after 4, 8, 12, 20 quarterly updates')
    print('    (start covariance: steady-state filtered covariance of the same parameters)')
    for econ in ('US', 'CA', 'EA'):
        for name, tab in (('v2022', T23), ('v2019', T19), ('v2016', T17)):
            p = params(tab, econ); P0 = steady(p)
            dz = np.zeros(9); dz[6:9] = 1.0                      # r*0 +1 pp, g0 unchanged
            dg = np.zeros(9); dg[3:6] = 1.0; dg[6:9] = -p['c']   # g0 +1 pp, r*0 unchanged
            a, b = carry(p, dz, P0), carry(p, dg, P0)
            sd = np.sqrt(p['c']**2*P0[3, 3] + 2*p['c']*P0[3, 6] + P0[6, 6])
            print(f'  {econ} {name}: r*0 +1 -> {a[3]:.3f} {a[7]:.3f} {a[11]:.3f} {a[19]:.3f};'
                  f'  g0 +1 (r*0 fixed) -> {b[3]:+.3f} {b[7]:+.3f} {b[11]:+.3f} {b[19]:+.3f};'
                  f'  steady sd(r*) {sd:.2f}')

def m2(reps):
    print(f'M2: older-vintage filter minus v2022 filter on the same simulated data, same true start'
          f' ({reps} reps, 60 years burn-in, 3 years filtered); diff at years 1, 2, 3')
    for econ in ('US', 'CA', 'EA'):
        p23 = params(T23, econ); P23 = steady(p23)
        for old_name, tab in (('v2019', T19), ('v2016', T17)):
            pold = params(tab, econ); Pold = steady(pold)
            for truth_name, truth in (('truth v2022', p23), (f'truth {old_name}', pold)):
                diff, e23, eo = [], [], []
                for s in range(reps):
                    d = simulate(truth, 4*63, 2000 + s)
                    t0 = 4*60 + 7
                    a = run_filter(p23, d, t0, 12, P23); b = run_filter(pold, d, t0, 12, Pold)
                    tr = d['rs'][t0+1:t0+13]
                    diff.append((b - a)[[3, 7, 11]]); e23.append((a - tr)[[3, 7, 11]]); eo.append((b - tr)[[3, 7, 11]])
                diff, e23, eo = map(np.array, (diff, e23, eo))
                rm = lambda e: np.sqrt((e**2).mean(0))
                print(f'  {econ} {old_name} - v2022, {truth_name}: diff mean {np.round(diff.mean(0), 3)}'
                      f' rms {np.round(rm(diff), 3)}; r* error rms v2022 {np.round(rm(e23), 3)}'
                      f' {old_name} {np.round(rm(eo), 3)}')

def m3(reps):
    print(f'M3: one-sided r* after 60 years of the same simulated history, older vintage minus v2022'
          f' ({reps} reps; truth v2022)')
    for econ in ('US', 'CA', 'EA'):
        p23 = params(T23, econ); P23 = steady(p23)
        for old_name, tab in (('v2019', T19), ('v2016', T17)):
            pold = params(tab, econ); Pold = steady(pold)
            diff = []
            for s in range(reps):
                d = simulate(p23, 4*61, 3000 + s)
                a = run_filter(p23, d, 7, 240, P23); b = run_filter(pold, d, 7, 240, Pold)
                diff.append(b[-1] - a[-1])
            diff = np.array(diff)
            print(f'  {econ} {old_name} - v2022: mean {diff.mean():+.3f} rms {np.sqrt((diff**2).mean()):.3f}'
                  f' p90 |diff| {np.quantile(np.abs(diff), 0.9):.3f}')

if __name__ == '__main__':
    reps = int(sys.argv[1]) if len(sys.argv) > 1 else 100
    for econ in ('US', 'CA', 'EA'):
        print(econ, 'v2016', {k: round(v, 4) for k, v in params(T17, econ).items()})
        print(econ, 'v2019', {k: round(v, 4) for k, v in params(T19, econ).items()})
        print(econ, 'v2022', {k: round(v, 4) for k, v in params(T23, econ).items()})
    m1()
    m2(reps)
    m3(reps)
