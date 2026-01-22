// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::full_checkpoint_content::Checkpoint;
use sui_types::full_checkpoint_content::CheckpointData;

use crate::EpochStartData;
use crate::KeyValueStoreWriter as _;
use crate::bigtable::store::BigTableStore;

/// Pipeline that writes epoch start data to BigTable.
pub struct EpochStartPipeline;

#[async_trait::async_trait]
impl Processor for EpochStartPipeline {
    const NAME: &'static str = "kvstore_epochs_start";
    type Value = EpochStartData;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let checkpoint_data: CheckpointData = checkpoint.as_ref().clone().into();

        match checkpoint_data.epoch_info()? {
            Some(epoch_info) => Ok(vec![EpochStartData::from(&epoch_info)]),
            None => Ok(vec![]),
        }
    }
}

#[async_trait::async_trait]
impl Handler for EpochStartPipeline {
    type Store = BigTableStore;
    type Batch = Vec<EpochStartData>;

    fn batch(
        &self,
        batch: &mut Self::Batch,
        values: &mut std::vec::IntoIter<Self::Value>,
    ) -> BatchStatus {
        batch.extend(values);
        if batch.is_empty() {
            BatchStatus::Pending
        } else {
            BatchStatus::Ready
        }
    }

    async fn commit<'a>(
        &self,
        batch: &Self::Batch,
        conn: &mut <Self::Store as Store>::Connection<'a>,
    ) -> anyhow::Result<usize> {
        for epoch_start in batch {
            conn.client().save_epoch_start(epoch_start).await?;
        }
        Ok(batch.len())
    }
}
