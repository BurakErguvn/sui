// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use bytes::Bytes;
use sui_indexer_alt_framework::pipeline::Processor;
use sui_types::full_checkpoint_content::Checkpoint;
use sui_types::storage::ObjectKey;

use crate::BigTableClient;
use crate::BigTableEntry;
use crate::BigTableRow;
use crate::Cell;
use crate::handlers::BigTableProcessor;
use crate::tables;

/// Pipeline that writes objects to BigTable.
/// Wrap with `BigTableHandler` for the full `concurrent::Handler` implementation.
pub struct ObjectsPipeline;

#[async_trait::async_trait]
impl Processor for ObjectsPipeline {
    const NAME: &'static str = "kvstore_objects";
    type Value = BigTableEntry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let timestamp_ms = checkpoint.summary.timestamp_ms;
        let mut entries = Vec::with_capacity(checkpoint.object_set.len());

        for object in checkpoint.object_set.iter() {
            let object_key = ObjectKey(object.id(), object.version());
            entries.push(
                BigTableRow {
                    row_key: BigTableClient::raw_object_key(&object_key)?,
                    cells: vec![Cell {
                        column: tables::DEFAULT_COLUMN,
                        value: Bytes::from(bcs::to_bytes(object)?),
                    }],
                    timestamp_ms: Some(timestamp_ms),
                }
                .into_entry(),
            );
        }

        Ok(entries)
    }
}

impl BigTableProcessor for ObjectsPipeline {
    const TABLE: &'static str = tables::objects::NAME;
}
