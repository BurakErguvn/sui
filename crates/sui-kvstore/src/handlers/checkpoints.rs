// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use bytes::Bytes;
use sui_indexer_alt_framework::pipeline::Processor;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::bigtable::make_entry;
use crate::bigtable::proto::bigtable::v2::mutate_rows_request::Entry;
use crate::handlers::BigTableProcessor;
use crate::tables;

/// Pipeline that writes checkpoint summaries to the `checkpoints` table in BigTable.
/// Wrap with `BigTableHandler` for the full `concurrent::Handler` implementation.
pub struct CheckpointsPipeline;

#[async_trait::async_trait]
impl Processor for CheckpointsPipeline {
    const NAME: &'static str = "kvstore_checkpoints";
    type Value = Entry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let summary = checkpoint.summary.data();
        let signatures = checkpoint.summary.auth_sig();
        let timestamp_ms = summary.timestamp_ms;

        use tables::checkpoints::col as cp;

        let entry = make_entry(
            summary.sequence_number.to_be_bytes().to_vec(),
            [
                (cp::SUMMARY, Bytes::from(bcs::to_bytes(summary)?)),
                (cp::SIGNATURES, Bytes::from(bcs::to_bytes(signatures)?)),
                (
                    cp::CONTENTS,
                    Bytes::from(bcs::to_bytes(&checkpoint.contents)?),
                ),
            ],
            Some(timestamp_ms),
        );

        Ok(vec![entry])
    }
}

impl BigTableProcessor for CheckpointsPipeline {
    const TABLE: &'static str = tables::checkpoints::NAME;
    const FANOUT: usize = 100;
}
