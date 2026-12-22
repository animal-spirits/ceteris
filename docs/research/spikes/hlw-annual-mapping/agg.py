"""Quarterly HLW model observed annually: exact aggregation facts and filter comparison.
Units: percent (gap 100*log, rates and inflation annualized percent, g annualized percent).
Study: docs/research/hlw-annual-mapping-2026-12-22.md (#1649). Run: python3 agg.py 300 (numpy only).
Seeds: aggregation checks 7, oracle fits 99 (point) and 99 (avg), replications 1000 to 1000+reps-1.
Every filter starts from the true state of the period before its first observation, with the true
lags (2026-12-22, #1660); annual means start from the annual means of y*, g and z."""
import numpy as np, sys

# US, HLW 2023 Table 1; a_y split and b_pi: HLW R-file values in Buncic (2021) Table 3 (HLW 2017
# model), a_y1 shifted so the sum matches Table 1's 0.936. Stand-ins, labelled in the study.
P = dict(a1=1.53991114 - (0.94135539 - 0.936), a2=-0.59855575, ar=-0.079, bpi=0.67083803, by=0.073,
         c=1.128, s_gap=0.452, s_pi=0.787, s_ys=0.500, s_g=0.145, s_z=0.118)

def roots(a1, a2):
    return np.roots([1, -a1, -a2])

def exact_facts(p):
    l = roots(p['a1'], p['a2'])
    A1 = np.real(l[0]**4 + l[1]**4); A2 = -np.real((l[0]*l[1])**4)
    m = 4
    out = dict(quarterly_roots=l, A1_point=A1, A2_point=A2,
               rw_point_var_factor=m, rw_avg_var_factor=(2*m*m+1)/(3*m),
               rw_avg_ma1_autocorr=(m*m-1)/(2*(2*m*m+1)))
    sg, sy = p['s_g'], p['s_ys']
    vE = 4*sy**2 + (14/16)*sg**2; vG = 4*sg**2; cEG = (6/4)*sg**2
    out.update(trend_E_sd=np.sqrt(vE), trend_G_sd=np.sqrt(vG), trend_corr=cEG/np.sqrt(vE*vG))
    return out

def simulated_facts(p, years=1_000_000, seed=7):
    """Monte Carlo check of exact_facts: a unit random walk and the (y*, g) trend block, simulated
    quarterly and aggregated to years by the fourth quarter and by the annual mean."""
    rng = np.random.default_rng(seed)
    x = np.cumsum(rng.standard_normal(4*years))
    dp = np.diff(x[3::4]); da = np.diff(x.reshape(years, 4).mean(1))
    ac = np.corrcoef(da[1:], da[:-1])[0, 1]
    g = np.cumsum(p['s_g']*rng.standard_normal(4*years))
    ys = np.cumsum(np.concatenate([[0.0], g[:-1]])/4 + p['s_ys']*rng.standard_normal(4*years))
    yA, gA = ys[3::4], g[3::4]
    E = yA[1:] - yA[:-1] - gA[:-1]; EG = np.diff(gA)
    return dict(rw_point_var_factor=dp.var(), rw_avg_var_factor=da.var(), rw_avg_ma1_autocorr=ac,
                trend_E_sd=E.std(), trend_G_sd=EG.std(), trend_corr=np.corrcoef(E, EG)[0, 1])

def simulate(p, years, seed, rbank=2.0, s_i=0.5):
    rng = np.random.default_rng(seed)
    T = 4*years + 8
    ys = np.zeros(T); g = np.full(T, 2.0); z = np.zeros(T); gap = np.zeros(T)
    pi = np.full(T, 2.0); i = np.full(T, 4.0); r = np.full(T, 2.0); rs = np.full(T, p['c']*2.0)
    z[:] = 2.0 - p['c']*2.0
    rs[:] = p['c']*g + z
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
        i[t] = rbank + pe + 0.5*(pe-2.0) + 0.5*gap[t] + s_i*rng.standard_normal()
        r[t] = i[t] - pe
    y = ys + gap
    return dict(y=y[8:], pi=pi[8:], r=r[8:], rs=rs[8:], ys=ys[8:], g=g[8:], z=z[8:], gap=gap[8:],
                i=i[8:], pi_all=pi, y_all=y, r_all=r, ys_all=ys, g_all=g, z_all=z)

def filt(ylist, pil, rl, ylag, p, Fdt, Q, x0, P0, pc):
    """State [ys, ys1, ys2, g, g1, g2, z, z1, z2]; dt = 1/4 (quarterly) or 1 (annual).
    pc(t) returns the Phillips-curve known part; rl(t) returns (r_{t-1}, r_{t-2})."""
    n = 9; x = x0.copy(); Pm = P0.copy(); out = []
    F = np.zeros((n, n)); F[0, 0] = 1; F[0, 3] = Fdt; F[1, 0] = 1; F[2, 1] = 1
    F[3, 3] = 1; F[4, 3] = 1; F[5, 4] = 1; F[6, 6] = 1; F[7, 6] = 1; F[8, 7] = 1
    for t in range(len(ylist)):
        x = F @ x; Pm = F @ Pm @ F.T + Q
        H = np.zeros((2, n)); h = p['ar']/2
        H[0, 0] = 1; H[0, 1] = -p['a1']; H[0, 2] = -p['a2']
        H[0, 4] = -h*p['c']; H[0, 7] = -h; H[0, 5] = -h*p['c']; H[0, 8] = -h
        H[1, 1] = -p['by']
        r1, r2 = rl(t); y1, y2 = ylag(t)
        v = np.array([ylist[t] - p['a1']*y1 - p['a2']*y2 - h*(r1 + r2),
                      pil[t] - pc(t) - p['by']*y1])
        R = np.diag([p['s_gap']**2, p['s_pi']**2])
        S = H @ Pm @ H.T + R; K = Pm @ H.T @ np.linalg.inv(S)
        x = x + K @ (v - H @ x); Pm = Pm - K @ H @ Pm
        out.append(p['c']*x[3] + x[6])
    return np.array(out)

def q_filter(d, p, P0scale=1.0):
    y, pi, r = d['y'], d['pi'], d['r']
    Q = np.zeros((9, 9)); Q[0, 0] = p['s_ys']**2; Q[3, 3] = p['s_g']**2; Q[6, 6] = p['s_z']**2
    # the state of quarter 7 (the one before the first observation, quarter 8) and its two lags
    ts, tg, tz = d['ys_all'], d['g_all'], d['z_all']
    x0 = np.array([ts[7], ts[6], ts[5], tg[7], tg[6], tg[5], tz[7], tz[6], tz[5]])
    P0 = np.diag([1, 1, 1, .25, .25, .25, .25, .25, .25])*P0scale
    pa = d['pi_all']; ya = d['y_all']; ra = d['r_all']
    pc = lambda t: p['bpi']*pa[t+7] + (1-p['bpi'])*pa[t+4:t+7].mean()
    rl = lambda t: (ra[t+7], ra[t+6]); yl = lambda t: (ya[t+7], ya[t+6])
    est = filt(y, pi, rl, yl, p, 0.25, Q, x0, P0, pc)
    return est[3::4], d['rs'][3::4]

def annual_data(d, mode):
    """mode 'point': Q4 level of y, Dec/Dec inflation, Q4 rate less that inflation (hlw.rs today).
    mode 'avg': annual means."""
    k = len(d['y'])//4
    y = d['y'][:4*k].reshape(k, 4); pi = d['pi'][:4*k].reshape(k, 4)
    i = d['i'][:4*k].reshape(k, 4)
    Pi = pi.mean(1)
    if mode == 'point':
        Y = y[:, 3]; R = i[:, 3] - Pi
    else:
        Y = y.mean(1); R = i.mean(1) - Pi
    return Y, Pi, R, d['rs'][3::4][:k]

def annual_of(x_all, mode, k):
    """Year k's annual value of a full-length quarterly series (year 0 is quarters 8 to 11)."""
    q = 8 + 4*k
    return x_all[q+3] if mode == 'point' else x_all[q:q+4].mean()

def annual_filter(Y, Pi, R, pa, x0, P0, Qa):
    k = len(Y)
    pc = lambda t: pa['bpi']*Pi[t-1] + (1-pa['bpi'])*Pi[t-2]
    rl = lambda t: (R[t-1], R[t-2]); yl = lambda t: (Y[t-1], Y[t-2])
    est = filt(Y[2:], Pi[2:], lambda t: rl(t+2), lambda t: yl(t+2), pa, 1.0, Qa, x0, P0,
               lambda t: pc(t+2))
    return est

def analytic_annual(p, corr=True):
    f = exact_facts(p)
    A1, A2 = f['A1_point'], f['A2_point']
    Ar = p['ar']*(1-A1-A2)/(1-p['a1']-p['a2'])
    mq = 3 - 2*p['bpi']; beta = 2 - mq/4; By = 4*p['by']*(2-beta)/mq
    # gap innovation sd: match unconditional variance of the AR(2) parts
    def var_ar2(a1, a2, s):
        r1 = a1/(1-a2); g0 = s**2/(1 - a1*r1 - a2*(a1*r1 + a2)); return g0
    vq = var_ar2(p['a1'], p['a2'], p['s_gap'])
    g0unit = var_ar2(A1, A2, 1.0); s_gap_a = np.sqrt(vq/g0unit)
    # inflation shock: the annual mean of four quarterly shocks (an approximation; the aggregate
    # carries the in-year propagation too, which the oracle mapping below picks up)
    pa = dict(a1=A1, a2=A2, ar=Ar, bpi=beta, by=By, c=p['c'], s_gap=s_gap_a, s_pi=p['s_pi']/2)
    Q = np.zeros((9, 9))
    Q[0, 0] = 4*p['s_ys']**2 + 14/16*p['s_g']**2; Q[3, 3] = 4*p['s_g']**2; Q[6, 6] = 4*p['s_z']**2
    if corr:
        Q[0, 3] = Q[3, 0] = 1.5*p['s_g']**2
    return pa, Q

def oracle_annual(p, years=20000, seed=99, mode='point'):
    """Pseudo-true annual-form parameters by least squares on a long simulation with the true
    gaps and r* known. A benchmark: it minimises the equations' residuals, not the filter's r*
    error, so it is not a bound on what an annual mapping can reach."""
    d = simulate(p, years, seed)
    Y, Pi, R, rs = annual_data(d, mode)
    k = len(Y)
    ys = d['ys'][3::4][:k] if mode == 'point' else d['ys'][:4*k].reshape(k, 4).mean(1)
    gap = Y - ys
    rsA = rs if mode == 'point' else d['rs'][:4*k].reshape(k, 4).mean(1)
    X = np.column_stack([gap[1:-1], gap[:-2], 0.5*((R[1:-1]-rsA[1:-1]) + (R[:-2]-rsA[:-2]))])
    b, *_ = np.linalg.lstsq(X, gap[2:], rcond=None); e1 = gap[2:] - X @ b
    # PC: Pi_t - Pi_{t-2} = beta (Pi_{t-1} - Pi_{t-2}) + By gap_{t-1}
    Xp = np.column_stack([Pi[1:-1]-Pi[:-2], gap[1:-1]])
    bp, *_ = np.linalg.lstsq(Xp, Pi[2:]-Pi[:-2], rcond=None); e2 = Pi[2:]-Pi[:-2] - Xp @ bp
    pa = dict(a1=b[0], a2=b[1], ar=b[2], bpi=bp[0], by=bp[1], c=p['c'], s_gap=e1.std(), s_pi=e2.std())
    # trend block: exact under point sampling; for averages use sample moments
    gA = d['g'][3::4][:k] if mode == 'point' else d['g'][:4*k].reshape(k, 4).mean(1)
    zA = d['z'][3::4][:k] if mode == 'point' else d['z'][:4*k].reshape(k, 4).mean(1)
    E = ys[1:] - ys[:-1] - gA[:-1]; EG = np.diff(gA); EZ = np.diff(zA)
    Q = np.zeros((9, 9)); C = np.cov(np.vstack([E, EG]))
    Q[0, 0] = C[0, 0]; Q[3, 3] = C[1, 1]; Q[0, 3] = Q[3, 0] = C[0, 1]; Q[6, 6] = EZ.var()
    return pa, Q

def run(reps=200, years=80, burn=20):
    f = exact_facts(P)
    print('exact facts:', {k: (np.round(v, 4) if not isinstance(v, np.ndarray) else np.round(v, 4)) for k, v in f.items()})
    print('simulated  :', {k: round(float(v), 4) for k, v in simulated_facts(P).items()})
    pa_an, Qa_an = analytic_annual(P)
    pa_or, Qa_or = oracle_annual(P)
    print('analytic annual:', {k: round(float(v), 4) for k, v in pa_an.items()},
          'Q sd', np.round(np.sqrt(np.diag(Qa_an))[[0, 3, 6]], 4))
    print('oracle annual  :', {k: round(float(v), 4) for k, v in pa_or.items()},
          'Q sd', np.round(np.sqrt(np.diag(Qa_or))[[0, 3, 6]], 4), 'corr',
          round(Qa_or[0, 3]/np.sqrt(Qa_or[0, 0]*Qa_or[3, 3]), 3))
    res = {k: [] for k in ['quarterly', 'annual_analytic', 'annual_oracle', 'annual_oracle_avg']}
    pa_ora, Qa_ora = oracle_annual(P, mode='avg')
    for s in range(reps):
        d = simulate(P, years, 1000 + s)
        eq, truth = q_filter(d, P)
        res['quarterly'].append((eq - truth)[burn:])
        qref = eq
        for name, (pa, Qa, mode) in {'annual_analytic': (pa_an, Qa_an, 'point'),
                                     'annual_oracle': (pa_or, Qa_or, 'point'),
                                     'annual_oracle_avg': (pa_ora, Qa_ora, 'avg')}.items():
            Y, Pi, R, rsA = annual_data(d, mode)
            # the first observation is year 2: start at year 1's true state, lags years 0 and -1
            x0 = np.array([annual_of(d[n], mode, k) for n in ('ys_all', 'g_all', 'z_all')
                           for k in (1, 0, -1)])
            P0 = np.diag([1, 1, 1, .25, .25, .25, .25, .25, .25])
            ea = annual_filter(Y, Pi, R, pa, x0, P0, Qa)
            res[name].append((ea - truth[2:2+len(ea)])[burn-2:])
            res.setdefault(name+'_vs_q', []).append((ea - qref[2:2+len(ea)])[burn-2:])
    for k, v in list(res.items()):
        e = np.concatenate(v)
        print(f'{k:20s} rmse {np.sqrt((e**2).mean()):.3f}  bias {e.mean():+.3f}  n {len(e)}')

if __name__ == '__main__':
    run(reps=int(sys.argv[1]) if len(sys.argv) > 1 else 100)
