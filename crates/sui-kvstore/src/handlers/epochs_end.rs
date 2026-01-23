// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::BigTableRow;
use crate::Cell;
use crate::EpochEndData;
use crate::bigtable::store::BigTableStore;
use crate::tables;

/// Pipeline that writes epoch end data to BigTable.
/// This is written when a new epoch starts (for the previous epoch).
pub struct EpochEndPipeline;

#[async_trait::async_trait]
impl Processor for EpochEndPipeline {
    const NAME: &'static str = "kvstore_epochs_end";
    type Value = BigTableRow;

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

        let row = BigTableRow {
            table: tables::epochs::NAME,
            row_key: epoch_id.to_be_bytes().to_vec(),
            cells: vec![Cell {
                column: tables::epochs::col::END,
                value: bcs::to_bytes(&end_data)?,
            }],
            timestamp_ms: end_data.end_timestamp_ms,
        };

        Ok(vec![row])
    }
}

#[async_trait::async_trait]
impl Handler for EpochEndPipeline {
    type Store = BigTableStore;
    type Batch = Vec<BigTableRow>;

    fn batch(
        &self,
        batch: &mut Self::Batch,
        values: &mut std::vec::IntoIter<Self::Value>,
    ) -> BatchStatus {
        batch.extend(values);
        BatchStatus::Ready
    }

    async fn commit<'a>(
        &self,
        batch: &Self::Batch,
        conn: &mut <Self::Store as Store>::Connection<'a>,
    ) -> anyhow::Result<usize> {
        if batch.is_empty() {
            return Ok(0);
        }
        let count = batch.len();
        conn.client().write_rows(batch).await?;
        Ok(count)
    }
}
