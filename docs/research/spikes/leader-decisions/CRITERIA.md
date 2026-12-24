# Reply rules under misread moves: criteria

Fixed before the first run of `reply_rules.py`, 2026-12-24.

Stage game per round, payoffs (mine): both hold 0, I escalate alone +1, I am hit alone -2, both
escalate -1. Each side misreads the other's move with probability eps, independently.

A reply rule passes when, at eps 0.05 and 0.125 and 0.95 rounds' weight on the next round:

- K1. Against itself, both sides hold in at least 80 percent of rounds.
- K2. Against a rival that always escalates, its mean payoff is at least -1.15 (-1 is the best
  possible).
- K3. Against a rival that only replies in kind (tit for tat), its mean payoff is at least tit for
  tat's own.
- K4. Over the four rivals (always holds, always escalates, tit for tat, itself), equally weighted,
  its mean payoff is the highest or within 0.05 of it.
