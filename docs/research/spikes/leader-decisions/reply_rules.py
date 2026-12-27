"""Toy comparison of reply rules between two leaders who misread moves. Not engine code."""

import math
import random
import sys
from collections.abc import Callable

HOLD, HIT = 0, 1
PAY = {(HOLD, HOLD): 0.0, (HIT, HOLD): 1.0, (HOLD, HIT): -2.0, (HIT, HIT): -1.0}
ROUNDS, RUNS, DISCOUNT, HORIZON = 200, 100, 0.95, 12
TYPES = ("conceder", "opportunist", "reciprocator")


class Rule:
    def __init__(self, act: Callable[[list[int], list[int], random.Random], int]):
        self._act = act

    def reset(self, eps: float) -> None: ...

    def act(self, mine: list[int], read: list[int], rng: random.Random) -> int:
        return self._act(mine, read, rng)


def generous(forgive: float) -> Rule:
    return Rule(lambda m, r, g: HIT if r and r[-1] == HIT and g.random() >= forgive else HOLD)


class Belief(Rule):
    """Bayes over three rival types, then the best of four plans over the horizon."""

    PLANS = ("hold", "hit", "hit_once", "mirror")

    def __init__(self, drift: float = 0.02, noise: float = 0.05):
        self.drift, self.noise = drift, noise

    def reset(self, eps: float) -> None:
        self.eps, self.p = eps, [1 / 3] * 3

    def _hit_prob(self, kind: str, my_last: int) -> float:
        if kind == "reciprocator":
            return 1 - self.eps if my_last == HIT else self.eps
        return float(kind == "opportunist")

    def _value(self, plan: str, kind: str, my_last: int, read_last: int) -> float:
        total, weight, mine_prob = 0.0, 1.0, 0.0
        rival = self._hit_prob(kind, my_last)
        for t in range(HORIZON):
            if plan == "mirror":
                mine_prob = read_last if t == 0 else seen
            else:
                mine_prob = float(plan == "hit" or (plan == "hit_once" and t == 0))
            total += weight * sum(
                (mine_prob if a else 1 - mine_prob) * (rival if b else 1 - rival) * PAY[a, b]
                for a in (0, 1)
                for b in (0, 1)
            )
            seen = rival * (1 - self.eps) + (1 - rival) * self.eps
            if kind == "reciprocator":
                rival = mine_prob * (1 - self.eps) + (1 - mine_prob) * self.eps
            weight *= DISCOUNT
        return total

    def act(self, mine: list[int], read: list[int], rng: random.Random) -> int:
        my_last = mine[-1] if mine else HOLD
        if read:
            before = mine[-2] if len(mine) > 1 else HOLD
            like = []
            for kind in TYPES:
                h = self._hit_prob(kind, before)
                seen = h * (1 - self.eps) + (1 - h) * self.eps
                like.append(seen if read[-1] == HIT else 1 - seen)
            post = [p * q for p, q in zip(self.p, like)]
            s = sum(post)
            self.p = [(1 - self.drift) * x / s + self.drift / 3 for x in post]
        read_last = read[-1] if read else HOLD
        values = {
            plan: sum(p * self._value(plan, k, my_last, read_last) for p, k in zip(self.p, TYPES))
            for plan in self.PLANS
        }
        best = max(values.values())
        weights = [math.exp((v - best) / self.noise) for v in values.values()]
        plan = rng.choices(self.PLANS, weights)[0]
        if plan == "mirror":
            return read_last
        return HOLD if plan == "hold" else HIT


class ReplyOdds(Rule):
    """Beliefs about two numbers: the odds the rival escalates after I do, and after I hold."""

    def __init__(self, after_hit: float = 0.7, after_hold: float = 0.1, weight: float = 4.0, noise: float = 0.05, anchored: bool = False):
        self.anchored = anchored
        self.prior = {HIT: after_hit, HOLD: after_hold}
        self.weight, self.noise = weight, noise

    def reset(self, eps: float) -> None:
        self.eps = eps
        self.hits = {k: v * self.weight for k, v in self.prior.items()}
        self.n = dict.fromkeys(self.prior, self.weight)

    def act(self, mine: list[int], read: list[int], rng: random.Random) -> int:
        if read:
            before = mine[-2] if len(mine) > 1 else HOLD
            q = self.hits[before] / self.n[before]
            right, wrong = (1 - self.eps, self.eps) if read[-1] == HIT else (self.eps, 1 - self.eps)
            real = q * right / (q * right + (1 - q) * wrong)
            for k, v in self.prior.items():
                self.hits[k] += 0.05 * (v * self.weight - self.hits[k])
                self.n[k] += 0.05 * (self.weight - self.n[k])
            self.hits[before] += real
            self.n[before] += 1
        q1, q0 = (self.hits[k] / self.n[k] for k in (HIT, HOLD))
        gain = 1.0 + DISCOUNT * (q1 - q0) * -2.0
        now = q1 if mine and mine[-1] == HIT else q0
        gain += now * (PAY[HIT, HIT] - PAY[HOLD, HIT] - 1.0)
        odds = gain / self.noise
        if self.anchored:
            habit = 0.9 if read[-2:] == [HIT, HIT] else 0.02
            odds += math.log(habit / (1 - habit))
        return HIT if rng.random() < 1 / (1 + math.exp(max(-700.0, min(700.0, -odds)))) else HOLD


RULES: dict[str, Callable[[], Rule]] = {
    "always holds": lambda: Rule(lambda m, r, g: HOLD),
    "always escalates": lambda: Rule(lambda m, r, g: HIT),
    "tit for tat": lambda: generous(0.0),
    "generous 1/3": lambda: generous(1 / 3),
    "tit for two tats": lambda: Rule(lambda m, r, g: HIT if r[-2:] == [HIT, HIT] else HOLD),
    "beliefs on types": Belief,
}


def play(a: str, b: str, eps: float, seed: str = "") -> tuple[float, float]:
    pay = both = 0.0
    for run in range(RUNS):
        rng = random.Random(f"{a}|{b}|{eps}|{run}{seed}")
        x, y = RULES[a](), RULES[b]()
        x.reset(eps), y.reset(eps)
        xm, ym, xr, yr = [], [], [], []
        for _ in range(ROUNDS):
            p, q = x.act(xm, xr, rng), y.act(ym, yr, rng)
            xm.append(p), ym.append(q)
            xr.append(q ^ (rng.random() < eps)), yr.append(p ^ (rng.random() < eps))
            pay += PAY[p, q]
            both += p == q == HOLD
    n = RUNS * ROUNDS
    return pay / n, both / n


RULES["noisy two tats"] = lambda: Rule(
    lambda m, r, g: HIT if g.random() < (0.9 if r[-2:] == [HIT, HIT] else 0.02) else HOLD
)
for q in (0.3, 0.5, 0.7, 0.9):
    RULES[f"replies {q}"] = lambda q=q: ReplyOdds(q)
for lam in (0.25, 0.5, 1.0):
    for q in (0.5, 0.7):
        RULES[f"anchored {lam} {q}"] = lambda lam=lam, q=q: ReplyOdds(q, noise=lam, anchored=True)


if __name__ == "__main__":
    eps, seed = float(sys.argv[1]), "".join(sys.argv[2:])
    columns = ("self hold", "self", "holds", "hits", "tft", "mean4")
    print(f"eps {eps}\n{'rule':18}" + "".join(f"{c:>10}" for c in columns))
    for rule in RULES:
        own, hold = play(rule, rule, eps, seed)
        v = [play(rule, r, eps, seed)[0] for r in ("always holds", "always escalates", "tit for tat")]
        print(f"{rule:18}" + "".join(f"{x:10.3f}" for x in (hold, own, *v, (own + sum(v)) / 4)))
