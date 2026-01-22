// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::base_types::ObjectID;
use sui_types::base_types::ObjectType;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::KeyValueStoreWriter as _;
use crate::bigtable::store::BigTableStore;

/// Pipeline that writes object types to BigTable.
pub struct ObjectTypesPipeline;

/// Collected object types from a checkpoint with timestamp for writing.
pub struct ObjectTypesBatch {
    pub object_types: Vec<(ObjectID, ObjectType)>,
    pub timestamp_ms: u64,
}

#[async_trait::async_trait]
impl Processor for ObjectTypesPipeline {
    const NAME: &'static str = "kvstore_object_types";
    type Value = ObjectTypesBatch;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let object_types: Vec<_> = checkpoint
            .object_set
            .iter()
            .map(|obj| (obj.id(), ObjectType::from(obj)))
            .collect();

        if object_types.is_empty() {
            return Ok(vec![]);
        }

        Ok(vec![ObjectTypesBatch {
            object_types,
            timestamp_ms: checkpoint.summary.timestamp_ms,
        }])
    }
}

#[async_trait::async_trait]
impl Handler for ObjectTypesPipeline {
    type Store = BigTableStore;
    type Batch = Option<ObjectTypesBatch>;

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
        conn.client()
            .save_object_types(&batch.object_types, batch.timestamp_ms)
            .await?;
        Ok(batch.object_types.len())
    }
}
