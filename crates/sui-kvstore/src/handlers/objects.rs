// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::full_checkpoint_content::Checkpoint;
use sui_types::object::Object;

use crate::KeyValueStoreWriter as _;
use crate::bigtable::store::BigTableStore;

/// Pipeline that writes objects to BigTable.
pub struct ObjectsPipeline;

/// Collected objects from a checkpoint with timestamp for writing.
pub struct ObjectsBatch {
    pub objects: Vec<Object>,
    pub timestamp_ms: u64,
}

#[async_trait::async_trait]
impl Processor for ObjectsPipeline {
    const NAME: &'static str = "kvstore_objects";
    type Value = ObjectsBatch;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let objects: Vec<Object> = checkpoint.object_set.iter().cloned().collect();
        if objects.is_empty() {
            return Ok(vec![]);
        }
        Ok(vec![ObjectsBatch {
            objects,
            timestamp_ms: checkpoint.summary.timestamp_ms,
        }])
    }
}

#[async_trait::async_trait]
impl Handler for ObjectsPipeline {
    type Store = BigTableStore;
    type Batch = Option<ObjectsBatch>;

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
        let Some(batch) = batch else {
            return Ok(0);
        };
        let object_refs: Vec<_> = batch.objects.iter().collect();
        conn.client()
            .save_objects(&object_refs, batch.timestamp_ms)
            .await?;
        Ok(batch.objects.len())
    }
}
