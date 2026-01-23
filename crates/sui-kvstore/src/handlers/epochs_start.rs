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
use crate::EpochStartData;
use crate::bigtable::store::BigTableStore;
use crate::tables;

/// Pipeline that writes epoch start data to BigTable.
pub struct EpochStartPipeline;

#[async_trait::async_trait]
impl Processor for EpochStartPipeline {
    const NAME: &'static str = "kvstore_epochs_start";
    type Value = BigTableRow;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let Some(epoch_info) = checkpoint.epoch_info()? else {
            return Ok(vec![]);
        };

        let epoch_start = EpochStartData::from(&epoch_info);
        let row = BigTableRow {
            table: tables::epochs::NAME,
            row_key: epoch_start.epoch.to_be_bytes().to_vec(),
            cells: vec![Cell {
                column: tables::epochs::col::START,
                value: bcs::to_bytes(&epoch_start)?,
            }],
            timestamp_ms: epoch_start.start_timestamp_ms,
        };

        Ok(vec![row])
    }
}

#[async_trait::async_trait]
impl Handler for EpochStartPipeline {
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
