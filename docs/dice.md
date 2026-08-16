# Dice Grammar

PoolAuPot dice rolls are deterministic, seeded and auditable.

## Supported Terms

Expressions are a sequence of dice or constants joined by `+` and `-`.

Examples:
- `2d6+1`
- `2d6+1d12-3`
- `4d6kh3`
- `2d20kh1`
- `6d6>=5`
- `1d6!+2`

## Modifiers

Selection modifiers:
- `khN`: keep highest `N` dice.
- `klN`: keep lowest `N` dice.
- `dhN`: drop highest `N` dice.
- `dlN`: drop lowest `N` dice.

Other modifiers:
- `!`: exploding dice, rerolling max-face results and adding the extra rolls.
- `>=N`: count rolls greater than or equal to `N` as successes.
- `<=N`: count rolls lower than or equal to `N` as successes.

Selection happens before success counting. Explosions happen while rolling, before selection.

## Audit Data

Each dice audit stores:
- original expression;
- seed and timestamp;
- all rolls;
- kept and dropped rolls;
- success count when a threshold modifier is used;
- signed subtotal per term and final total.

The engine caps exploding rolls to avoid runaway expressions.
