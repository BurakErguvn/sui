// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use bytes::Bytes;
use sui_indexer_alt_framework::pipeline::Processor;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::BigTableEntry;
use crate::BigTableRow;
use crate::Cell;
use crate::EpochEndData;
use crate::handlers::BigTableProcessor;
use crate::tables;

/// Pipeline that writes epoch end data to BigTable.
/// This is written when a new epoch starts (for the previous epoch).
/// Wrap with `BigTableHandler` for the full `concurrent::Handler` implementation.
pub struct EpochEndPipeline;

#[async_trait::async_trait]
impl Processor for EpochEndPipeline {
    const NAME: &'static str = "kvstore_epochs_end";
    type Value = BigTableEntry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let Some(epoch_info) = checkpoint.epoch_info()? else {
            return Ok(vec![]);
        };

        if epoch_info.epoch == 0 {
            return Ok(vec![]);
        }

        let epoch_id = epoch_info.epoch - 1;
        let end_data = EpochEndData {
            end_timestamp_ms: epoch_info.start_timestamp_ms,
            end_checkpoint: epoch_info.start_checkpoint.map(|sq| sq - 1),
        };

        let entry = BigTableRow {
            row_key: epoch_id.to_be_bytes().to_vec(),
            cells: vec![Cell {
                column: tables::epochs::col::END,
                value: Bytes::from(bcs::to_bytes(&end_data)?),
            }],
            timestamp_ms: end_data.end_timestamp_ms,
        }
        .into_entry();

        Ok(vec![entry])
    }
}

impl BigTableProcessor for EpochEndPipeline {
    const TABLE: &'static str = tables::epochs::NAME;
}
