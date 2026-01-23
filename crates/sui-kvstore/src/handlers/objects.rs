// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::full_checkpoint_content::Checkpoint;
use sui_types::storage::ObjectKey;

use crate::BigTableClient;
use crate::BigTableRow;
use crate::Cell;
use crate::bigtable::store::BigTableStore;
use crate::tables;

/// Pipeline that writes objects to BigTable.
pub struct ObjectsPipeline;

#[async_trait::async_trait]
impl Processor for ObjectsPipeline {
    const NAME: &'static str = "kvstore_objects";
    type Value = BigTableRow;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let timestamp_ms = checkpoint.summary.timestamp_ms;
        let mut rows = Vec::with_capacity(checkpoint.object_set.len());

        for object in checkpoint.object_set.iter() {
            let object_key = ObjectKey(object.id(), object.version());
            rows.push(BigTableRow {
                table: tables::objects::NAME,
                row_key: BigTableClient::raw_object_key(&object_key)?,
                cells: vec![Cell {
                    column: tables::DEFAULT_COLUMN,
                    value: bcs::to_bytes(object)?,
                }],
                timestamp_ms: Some(timestamp_ms),
            });
        }

        Ok(rows)
    }
}

#[async_trait::async_trait]
impl Handler for ObjectsPipeline {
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
