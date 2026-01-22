// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::full_checkpoint_content::Checkpoint;
use sui_types::full_checkpoint_content::CheckpointData;

use crate::EpochEndData;
use crate::KeyValueStoreWriter as _;
use crate::bigtable::store::BigTableStore;

/// Pipeline that writes epoch end data to BigTable.
/// This is written when a new epoch starts (for the previous epoch).
pub struct EpochEndPipeline;

/// Epoch end data with the epoch ID.
pub struct EpochEndBatch {
    pub epoch_id: u64,
    pub end_data: EpochEndData,
}

#[async_trait::async_trait]
impl Processor for EpochEndPipeline {
    const NAME: &'static str = "kvstore_epochs_end";
    type Value = EpochEndBatch;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let checkpoint_data: CheckpointData = checkpoint.as_ref().clone().into();

        match checkpoint_data.epoch_info()? {
            Some(epoch_info) if epoch_info.epoch > 0 => {
                let end_data = EpochEndData {
                    end_timestamp_ms: epoch_info.start_timestamp_ms,
                    end_checkpoint: epoch_info.start_checkpoint.map(|sq| sq - 1),
                };
                Ok(vec![EpochEndBatch {
                    epoch_id: epoch_info.epoch - 1,
                    end_data,
                }])
            }
            _ => Ok(vec![]),
        }
    }
}

#[async_trait::async_trait]
impl Handler for EpochEndPipeline {
    type Store = BigTableStore;
    type Batch = Option<EpochEndBatch>;

    fn batch(
        &self,
        batch: &mut Self::Batch,
        values: &mut std::vec::IntoIter<Self::Value>,
    ) -> BatchStatus {
        if let Some(value) = values.next() {
            *batch = Some(value);
            BatchStatus::Ready
        } else {
            BatchStatus::Pending
        }
    }

    async fn commit<'a>(
        &self,
        batch: &Self::Batch,
        conn: &mut <Self::Store as Store>::Connection<'a>,
    ) -> anyhow::Result<usize> {
        let Some(epoch_end) = batch else {
            return Ok(0);
        };
        conn.client()
            .save_epoch_end(epoch_end.epoch_id, &epoch_end.end_data)
            .await?;
        Ok(1)
    }
}
