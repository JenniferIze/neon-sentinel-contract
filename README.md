# Neon Sentinel

On-chain backend for the **Neon Sentinel** game. The Phaser game runs off-chain; this Linera application validates and stores competitive results, runs weekly/monthly/yearly competitions, and tracks player unlocks.

## What This Contract Does

- **Score submission** — Players submit `(score, deepest_layer)`; only higher scores are accepted for the current week.
- **Weekly competitions** — Each week the highest-scoring player is recorded as the weekly winner and can claim a reward (unlocks the *drone*).
- **Monthly tournaments** — The best weekly performance in each month becomes the monthly winner (unlocks *hero_sidekick*).
- **Yearly champion** — The last monthly winner of the year is stored as the yearly champion.
- **Unlocks** — Progress and wins unlock content via a per-player bitmask:
  - Reach **layer 3** → unlock *hero_2*
  - Reach **layer 5** → unlock *hero_3*
  - **Win weekly** and claim → unlock *drone*
  - **Win monthly** → unlock *hero_sidekick*

## Tech Stack

- **Linera** — Contract and service (Wasm) using the Linera SDK.
- **Linera Views** — State is stored with `RegisterView`, `MapView`, and `LogView` (no single counter; full game state).
- **GraphQL** — Queries go through the service; mutations (e.g. submit score, claim reward) are operations.

## Operations

| Operation | Description |
|-----------|-------------|
| `SubmitScore { score, deepest_layer }` | Submit a run. Returns `NewHighScore(score)`, `Accepted`, or `RejectedLowScore`. |
| `ClaimWeeklyReward` | Weekly winner claims the reward (grants *drone* unlock). |

## GraphQL Queries

| Query | Description |
|-------|-------------|
| `weeklyLeaderboard` | Current week’s leaderboard: `{ owner, score }[]` sorted by score. |
| `currentSector` | Current time sector: `{ week, month, year }`. |
| `champions` | Recent weekly/monthly winner owner strings and the yearly champion. |
| `myStats(owner: String)` | For an owner (hex, e.g. `0x...`): `{ score, deepest_layer, unlocks }`. |

## State (Linera Views)

- **Current period** — `week`, `month`, `year` indices (from timestamp).
- **Player data** — Best score and deepest layer per player for the current week; monthly scores for the current month.
- **Winners** — `weekly_winners` and `monthly_winners` logs; `yearly_winner` register; `last_weekly_winner` / `last_monthly_winner` for claiming and rollover.
- **Unlocks** — `player_unlocks: MapView<Owner, u32>` bitmask per player.

## Build & Test

```bash
cargo build
cargo test
```

Requires a Linera-compatible Rust toolchain (see `rust-toolchain.toml`).

## License

Apache-2.0 (see repository root).
