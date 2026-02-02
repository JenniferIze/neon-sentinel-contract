#![cfg_attr(target_arch = "wasm32", no_main)]

mod state;

use linera_sdk::{
    linera_base_types::{AccountOwner, WithContractAbi},
    views::{RootView, View},
    Contract, ContractRuntime,
};

use neon_sentinel::{Operation, OperationResponse};
use state::{unlock_bits, NeonSentinelState, TimePeriod};

pub struct NeonSentinelContract {
    state: NeonSentinelState,
    runtime: ContractRuntime<Self>,
}

linera_sdk::contract!(NeonSentinelContract);

impl WithContractAbi for NeonSentinelContract {
    type Abi = neon_sentinel::NeonSentinelAbi;
}

impl Contract for NeonSentinelContract {
    type Message = ();
    type Parameters = ();
    type InstantiationArgument = ();
    type EventValue = ();

    async fn load(runtime: ContractRuntime<Self>) -> Self {
        let state = NeonSentinelState::load(runtime.root_view_storage_context())
            .await
            .expect("Failed to load state");
        NeonSentinelContract { state, runtime }
    }

    async fn instantiate(&mut self, _argument: Self::InstantiationArgument) {
        self.runtime.application_parameters();
    }

    async fn execute_operation(&mut self, operation: Self::Operation) -> Self::Response {
        self.ensure_period_updated().await;
        match operation {
            Operation::SubmitScore {
                score,
                deepest_layer,
            } => self.submit_score(score, deepest_layer).await,
            Operation::ClaimWeeklyReward => self.claim_weekly_reward().await,
        }
    }

    async fn execute_message(&mut self, _message: Self::Message) {}

    async fn store(mut self) {
        self.state.save().await.expect("Failed to save state");
    }
}

impl NeonSentinelContract {
    /// Microseconds per week (7 days).
    const MICROS_PER_WEEK: u64 = 7 * 24 * 3600 * 1_000_000;
    /// Microseconds per month (approx 30 days).
    const MICROS_PER_MONTH: u64 = 30 * 24 * 3600 * 1_000_000;
    /// Microseconds per year (365 days).
    const MICROS_PER_YEAR: u64 = 365 * 24 * 3600 * 1_000_000;

    fn timestamp_to_period(&self, micros: u64) -> TimePeriod {
        TimePeriod {
            week: micros / Self::MICROS_PER_WEEK,
            month: micros / Self::MICROS_PER_MONTH,
            year: micros / Self::MICROS_PER_YEAR,
        }
    }

    async fn ensure_period_updated(&mut self) {
        let now = self.runtime.system_time();
        let micros = now.micros();
        let new_period = self.timestamp_to_period(micros);
        let current = self.state.current_period.get();
        if new_period.week > current.week {
            self.do_week_rollover(current.week).await;
            if new_period.month > current.month {
                self.do_month_rollover(current.month).await;
                if new_period.year > current.year {
                    self.do_year_rollover().await;
                }
            }
        } else if new_period.month > current.month {
            self.do_month_rollover(current.month).await;
            if new_period.year > current.year {
                self.do_year_rollover().await;
            }
        } else if new_period.year > current.year {
            self.do_year_rollover().await;
        }
        self.state.current_period.set(new_period);
    }

    async fn do_week_rollover(&mut self, week: u64) {
        let entries = self
            .state
            .player_scores
            .index_values()
            .await
            .expect("player_scores index_values");
        let winner = entries
            .into_iter()
            .max_by_key(|(_, score)| *score)
            .map(|(owner, score)| (owner, score));
        if let Some((owner, winner_score)) = winner {
            self.state
                .weekly_winners
                .push((week, owner))
                .expect("weekly_winners push");
            self.state.last_weekly_winner.set(Some(owner));
            let prev = self
                .state
                .monthly_scores
                .get(&owner)
                .await
                .expect("get")
                .unwrap_or(0);
            self.state
                .monthly_scores
                .insert(&owner, prev.max(winner_score))
                .expect("monthly_scores insert");
        } else {
            self.state.last_weekly_winner.set(None);
        }
        self.state.player_scores.clear();
        self.state.player_deepest_layers.clear();
    }

    async fn do_month_rollover(&mut self, month: u64) {
        let entries = self
            .state
            .monthly_scores
            .index_values()
            .await
            .expect("monthly_scores index_values");
        let winner = entries
            .into_iter()
            .max_by_key(|(_, score)| *score)
            .map(|(owner, _)| owner);
        if let Some(owner) = winner {
            self.state
                .monthly_winners
                .push((month, owner))
                .expect("monthly_winners push");
            self.state.last_monthly_winner.set(Some(owner));
            let mut unlocks = self
                .state
                .player_unlocks
                .get(&owner)
                .await
                .expect("get")
                .unwrap_or(0);
            unlocks |= unlock_bits::HERO_SIDEKICK;
            self.state
                .player_unlocks
                .insert(&owner, unlocks)
                .expect("insert");
        } else {
            self.state.last_monthly_winner.set(None);
        }
        self.state.monthly_scores.clear();
    }

    async fn do_year_rollover(&mut self) {
        let last = self.state.last_monthly_winner.get().clone();
        self.state.yearly_winner.set(last);
    }

    async fn submit_score(&mut self, score: u64, deepest_layer: u8) -> OperationResponse {
        let Some(owner) = self.runtime.authenticated_signer() else {
            return OperationResponse::RejectedLowScore;
        };
        self.runtime
            .check_account_permission(owner)
            .expect("check_account_permission");

        let current_best = self
            .state
            .player_scores
            .get(&owner)
            .await
            .expect("get")
            .unwrap_or(0);
        if score < current_best {
            return OperationResponse::RejectedLowScore;
        }
        if score == current_best {
            let current_layer = self
                .state
                .player_deepest_layers
                .get(&owner)
                .await
                .expect("get")
                .unwrap_or(0);
            if deepest_layer > current_layer {
                self.state
                    .player_deepest_layers
                    .insert(&owner, deepest_layer)
                    .expect("insert");
            }
            return OperationResponse::Accepted;
        }

        self.state
            .player_scores
            .insert(&owner, score)
            .expect("insert");
        self.state
            .player_deepest_layers
            .insert(&owner, deepest_layer)
            .expect("insert");

        let mut unlocks = self
            .state
            .player_unlocks
            .get(&owner)
            .await
            .expect("get")
            .unwrap_or(0);
        if deepest_layer >= 3 {
            unlocks |= unlock_bits::HERO_2;
        }
        if deepest_layer >= 5 {
            unlocks |= unlock_bits::HERO_3;
        }
        self.state
            .player_unlocks
            .insert(&owner, unlocks)
            .expect("insert");

        OperationResponse::NewHighScore(score)
    }

    async fn claim_weekly_reward(&mut self) -> OperationResponse {
        let Some(owner) = self.runtime.authenticated_signer() else {
            return OperationResponse::RejectedLowScore;
        };
        self.runtime
            .check_account_permission(owner)
            .expect("check_account_permission");

        let last_winner = self.state.last_weekly_winner.get();
        if last_winner != Some(owner) {
            return OperationResponse::RejectedLowScore;
        }
        self.state.last_weekly_winner.set(None);
        let mut unlocks = self
            .state
            .player_unlocks
            .get(&owner)
            .await
            .expect("get")
            .unwrap_or(0);
        unlocks |= unlock_bits::DRONE;
        self.state
            .player_unlocks
            .insert(&owner, unlocks)
            .expect("insert");
        OperationResponse::Accepted
    }
}

#[cfg(test)]
mod tests {
    use futures::FutureExt as _;
    use linera_sdk::{util::BlockingWait, views::View, Contract, ContractRuntime};

    use neon_sentinel::{Operation, OperationResponse};

    use super::{NeonSentinelContract, NeonSentinelState};
    use crate::state::TimePeriod;

    #[test]
    fn submit_score_requires_auth() {
        let runtime = ContractRuntime::new().with_application_parameters(());
        let state = NeonSentinelState::load(runtime.root_view_storage_context())
            .blocking_wait()
            .expect("load");
        let mut contract = NeonSentinelContract { state, runtime };
        let response = contract
            .execute_operation(Operation::SubmitScore {
                score: 100,
                deepest_layer: 2,
            })
            .now_or_never()
            .expect("execute");
        assert_eq!(response, OperationResponse::RejectedLowScore);
    }

    fn create_and_instantiate_app() -> NeonSentinelContract {
        let runtime = ContractRuntime::new().with_application_parameters(());
        let mut contract = NeonSentinelContract {
            state: NeonSentinelState::load(runtime.root_view_storage_context())
                .blocking_wait()
                .expect("load"),
            runtime,
        };
        contract
            .instantiate(())
            .now_or_never()
            .expect("instantiate");
        contract.state.current_period.set(TimePeriod::default());
        contract
    }
}
