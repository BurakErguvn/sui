// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use bytes::Bytes;
use sui_indexer_alt_framework::pipeline::Processor;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::BigTableEntry;
use crate::BigTableRow;
use crate::Cell;
use crate::EpochStartData;
use crate::handlers::BigTableProcessor;
use crate::tables;

/// Pipeline that writes epoch start data to BigTable.
/// Wrap with `BigTableHandler` for the full `concurrent::Handler` implementation.
pub struct EpochStartPipeline;

#[async_trait::async_trait]
impl Processor for EpochStartPipeline {
    const NAME: &'static str = "kvstore_epochs_start";
    type Value = BigTableEntry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let Some(epoch_info) = checkpoint.epoch_info()? else {
            return Ok(vec![]);
        };

        let epoch_start = EpochStartData::from(&epoch_info);
        let entry = BigTableRow {
            row_key: epoch_start.epoch.to_be_bytes().to_vec(),
            cells: vec![Cell {
                column: tables::epochs::col::START,
                value: Bytes::from(bcs::to_bytes(&epoch_start)?),
            }],
            timestamp_ms: epoch_start.start_timestamp_ms,
        }
        .into_entry();

        Ok(vec![entry])
    }
}

impl BigTableProcessor for EpochStartPipeline {
    const TABLE: &'static str = tables::epochs::NAME;
}
