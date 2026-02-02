// Copyright (c) Zefchain Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

//! Neon Sentinel ABI: operations, responses, and GraphQL service types.

use async_graphql::{Request, Response};
use linera_sdk::{
    graphql::GraphQLMutationRoot,
    linera_base_types::{ContractAbi, ServiceAbi},
};
use serde::{Deserialize, Serialize};

pub struct NeonSentinelAbi;

impl ContractAbi for NeonSentinelAbi {
    type Operation = Operation;
    type Response = OperationResponse;
}

impl ServiceAbi for NeonSentinelAbi {
    type Query = Request;
    type QueryResponse = Response;
}

/// Application operations.
#[derive(Debug, Clone, Deserialize, Serialize, GraphQLMutationRoot)]
pub enum Operation {
    /// Submit a score and deepest layer reached.
    SubmitScore {
        score: u64,
        deepest_layer: u8,
    },
    /// Claim the weekly reward (if caller is the weekly winner).
    ClaimWeeklyReward,
}

/// Response from contract operations.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum OperationResponse {
    /// Operation accepted (e.g. score recorded but not a new high score).
    Accepted,
    /// New high score achieved.
    NewHighScore(u64),
    /// Score rejected because it is lower than current best.
    RejectedLowScore,
}
