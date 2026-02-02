// Copyright (c) Zefchain Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

//! Neon Sentinel application state using Linera views.
//!
//! Stores current period (week/month/year), player scores, deepest layers,
//! weekly/monthly/yearly winners, and player unlock bitmasks.

use linera_sdk::{
    linera_base_types::AccountOwner,
    views::{linera_views, LogView, MapView, RegisterView, RootView, ViewStorageContext},
};

/// Current time period indices (week, month, year since epoch or similar).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct TimePeriod {
    pub week: u64,
    pub month: u64,
    pub year: u64,
}

/// Neon Sentinel application state.
///
/// - **RegisterView**: current week, month, year; yearly winner.
/// - **MapView**: player scores, deepest layers, player unlocks (bitmask).
/// - **LogView**: weekly winners, monthly winners (append-only).
#[derive(RootView)]
#[view(context = ViewStorageContext)]
pub struct NeonSentinelState {
    /// Current period (week, month, year indices).
    pub current_period: RegisterView<TimePeriod>,
    /// Best score per player for the current week.
    pub player_scores: MapView<AccountOwner, u64>,
    /// Deepest layer reached per player (current week).
    pub player_deepest_layers: MapView<AccountOwner, u8>,
    /// Weekly winners: (week_index, winner_owner). Pushed on week rollover.
    pub weekly_winners: LogView<(u64, AccountOwner)>,
    /// Best score per player in the current month (for monthly winner).
    pub monthly_scores: MapView<AccountOwner, u64>,
    /// Monthly winners: (month_index, winner_owner). Pushed on month rollover.
    pub monthly_winners: LogView<(u64, AccountOwner)>,
    /// Yearly winner for the most recent completed year (owner only).
    pub yearly_winner: RegisterView<Option<AccountOwner>>,
    /// Winner of the most recently completed week (for ClaimWeeklyReward).
    pub last_weekly_winner: RegisterView<Option<AccountOwner>>,
    /// Winner of the most recently completed month (for granting hero_sidekick on claim).
    pub last_monthly_winner: RegisterView<Option<AccountOwner>>,
    /// Player unlock bitmask per owner. Bits: hero_2=1, hero_3=2, drone=4, hero_sidekick=8.
    pub player_unlocks: MapView<AccountOwner, u32>,
}

/// Unlock bitmask constants.
pub mod unlock_bits {
    /// Unlock hero_2 (reach layer 3).
    pub const HERO_2: u32 = 1 << 0;
    /// Unlock hero_3 (reach layer 5).
    pub const HERO_3: u32 = 1 << 1;
    /// Unlock drone (win weekly).
    pub const DRONE: u32 = 1 << 2;
    /// Unlock hero_sidekick (win monthly).
    pub const HERO_SIDEKICK: u32 = 1 << 3;
}
