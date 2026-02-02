#![cfg_attr(target_arch = "wasm32", no_main)]

mod state;

use std::sync::Arc;

use async_graphql::{EmptySubscription, Object, Schema};
use linera_sdk::{
    graphql::GraphQLMutationRoot,
    linera_base_types::{AccountOwner, WithServiceAbi},
    views::View,
    Service, ServiceRuntime,
};

use neon_sentinel::Operation;

use self::state::NeonSentinelState;

pub struct NeonSentinelService {
    state: Arc<NeonSentinelState>,
    runtime: Arc<ServiceRuntime<Self>>,
}

linera_sdk::service!(NeonSentinelService);

impl WithServiceAbi for NeonSentinelService {
    type Abi = neon_sentinel::NeonSentinelAbi;
}

impl Service for NeonSentinelService {
    type Parameters = ();

    async fn new(runtime: ServiceRuntime<Self>) -> Self {
        let state = NeonSentinelState::load(runtime.root_view_storage_context())
            .await
            .expect("Failed to load state");
        NeonSentinelService {
            state: Arc::new(state),
            runtime: Arc::new(runtime),
        }
    }

    async fn handle_query(&self, query: Self::Query) -> Self::QueryResponse {
        Schema::build(
            QueryRoot {
                state: self.state.clone(),
            },
            Operation::mutation_root(self.runtime.clone()),
            EmptySubscription,
        )
        .finish()
        .execute(query)
        .await
    }
}

struct QueryRoot {
    state: Arc<NeonSentinelState>,
}

#[derive(Clone, async_graphql::SimpleObject)]
struct LeaderboardEntry {
    owner: String,
    score: u64,
}

#[derive(Clone, async_graphql::SimpleObject)]
struct CurrentSector {
    week: u64,
    month: u64,
    year: u64,
}

#[derive(Clone, async_graphql::SimpleObject)]
struct Champions {
    weekly: Vec<String>,
    monthly: Vec<String>,
    yearly: Option<String>,
}

#[derive(Clone, async_graphql::SimpleObject)]
struct PlayerStats {
    score: u64,
    deepest_layer: u8,
    unlocks: u32,
}

#[Object]
impl QueryRoot {
    /// Current week's leaderboard (owner, score) sorted by score descending.
    async fn weekly_leaderboard(&self) -> Result<Vec<LeaderboardEntry>, async_graphql::Error> {
        let entries = self
            .state
            .player_scores
            .index_values()
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let mut out: Vec<LeaderboardEntry> = entries
            .into_iter()
            .map(|(owner, score)| LeaderboardEntry {
                owner: owner.to_string(),
                score,
            })
            .collect();
        out.sort_by(|a, b| b.score.cmp(&a.score));
        Ok(out)
    }

    /// Current time sector (week, month, year indices).
    async fn current_sector(&self) -> CurrentSector {
        let p = self.state.current_period.get();
        CurrentSector {
            week: p.week,
            month: p.month,
            year: p.year,
        }
    }

    /// Champions: recent weekly/monthly winners and yearly winner.
    async fn champions(&self) -> Result<Champions, async_graphql::Error> {
        let count = 10usize;
        let weekly_len = self.state.weekly_winners.count();
        let start_weekly = weekly_len.saturating_sub(count);
        let mut weekly = Vec::new();
        for i in start_weekly..weekly_len {
            if let Some((_, owner)) = self
                .state
                .weekly_winners
                .get(i)
                .await
                .ok()
                .flatten()
            {
                weekly.push(owner.to_string());
            }
        }
        let monthly_len = self.state.monthly_winners.count();
        let start_monthly = monthly_len.saturating_sub(count);
        let mut monthly = Vec::new();
        for i in start_monthly..monthly_len {
            if let Some((_, owner)) = self.state.monthly_winners.get(i).await.ok().flatten() {
                monthly.push(owner.to_string());
            }
        }
        let yearly = self
            .state
            .yearly_winner
            .get()
            .map(|o| o.map(|owner| owner.to_string()))
            .flatten();
        Ok(Champions {
            weekly,
            monthly,
            yearly,
        })
    }

    /// Stats for a player by owner (hex string, e.g. 0x...).
    async fn my_stats(&self, owner: String) -> Result<Option<PlayerStats>, async_graphql::Error> {
        let owner: AccountOwner = owner
            .parse()
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let score = self
            .state
            .player_scores
            .get(&owner)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?
            .unwrap_or(0);
        let deepest_layer = self
            .state
            .player_deepest_layers
            .get(&owner)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?
            .unwrap_or(0);
        let unlocks = self
            .state
            .player_unlocks
            .get(&owner)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?
            .unwrap_or(0);
        Ok(Some(PlayerStats {
            score,
            deepest_layer,
            unlocks,
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use async_graphql::Request;
    use futures::FutureExt as _;
    use linera_sdk::{util::BlockingWait, views::View, Service, ServiceRuntime};

    use super::{NeonSentinelService, NeonSentinelState};

    #[test]
    fn query_current_sector() {
        let runtime = Arc::new(ServiceRuntime::<NeonSentinelService>::new());
        let state = NeonSentinelState::load(runtime.root_view_storage_context())
            .blocking_wait()
            .expect("load");
        let service = NeonSentinelService {
            state: Arc::new(state),
            runtime,
        };
        let request = Request::new("{ currentSector { week month year } }");
        let _response = service
            .handle_query(request)
            .now_or_never()
            .expect("query");
    }
}
