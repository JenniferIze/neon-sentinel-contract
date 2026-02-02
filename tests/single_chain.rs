// Copyright (c) Zefchain Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

//! Integration testing for the neon_sentinel application.

#![cfg(not(target_arch = "wasm32"))]

use neon_sentinel::Operation;
use linera_sdk::test::{QueryOutcome, TestValidator};

/// Creates the application and queries currentSector (GraphQL).
#[tokio::test(flavor = "multi_thread")]
async fn single_chain_test() {
    let (validator, module_id) =
        TestValidator::with_current_module::<neon_sentinel::NeonSentinelAbi, (), ()>().await;
    let mut chain = validator.new_chain().await;

    let application_id = chain
        .create_application(module_id, (), (), vec![])
        .await;

    chain
        .add_block(|block| {
            block.with_operation(application_id, Operation::SubmitScore {
                score: 100,
                deepest_layer: 3,
            });
        })
        .await;

    let QueryOutcome { response, .. } = chain
        .graphql_query(
            application_id,
            "query { currentSector { week month year } weeklyLeaderboard { owner score } }",
        )
        .await;
    let sector = &response["currentSector"];
    assert!(sector.get("week").is_some());
    assert!(sector.get("month").is_some());
    assert!(sector.get("year").is_some());
    let leaderboard = response["weeklyLeaderboard"].as_array();
    assert!(leaderboard.is_some());
}
