// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::base_types::ObjectType;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::BigTableRow;
use crate::Cell;
use crate::bigtable::store::BigTableStore;
use crate::tables;

/// Pipeline that writes object types to BigTable.
pub struct ObjectTypesPipeline;

#[async_trait::async_trait]
impl Processor for ObjectTypesPipeline {
    const NAME: &'static str = "kvstore_object_types";
    type Value = BigTableRow;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let timestamp_ms = checkpoint.summary.timestamp_ms;
        let mut rows = Vec::with_capacity(checkpoint.object_set.len());

        for obj in checkpoint.object_set.iter() {
            let object_type = ObjectType::from(obj);
            rows.push(BigTableRow {
                table: tables::object_types::NAME,
                row_key: obj.id().to_vec(),
                cells: vec![Cell {
                    column: tables::DEFAULT_COLUMN,
                    value: bcs::to_bytes(&object_type)?,
                }],
                timestamp_ms: Some(timestamp_ms),
            });
        }

        Ok(rows)
    }
}

#[async_trait::async_trait]
impl Handler for ObjectTypesPipeline {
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
