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
use crate::bigtable::store::BigTableStore;
use crate::tables;

/// Pipeline that writes checkpoint summaries to the `checkpoints` table in BigTable.
pub struct CheckpointsPipeline;

#[async_trait::async_trait]
impl Processor for CheckpointsPipeline {
    const NAME: &'static str = "kvstore_checkpoints";
    type Value = BigTableRow;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let summary = checkpoint.summary.data();
        let signatures = checkpoint.summary.auth_sig();
        let timestamp_ms = summary.timestamp_ms;
        let sequence_key = summary.sequence_number.to_be_bytes().to_vec();

        use tables::checkpoints::col as cp;

        let row = BigTableRow {
            table: tables::checkpoints::NAME,
            row_key: sequence_key,
            cells: vec![
                Cell {
                    column: cp::SUMMARY,
                    value: bcs::to_bytes(summary)?,
                },
                Cell {
                    column: cp::SIGNATURES,
                    value: bcs::to_bytes(signatures)?,
                },
                Cell {
                    column: cp::CONTENTS,
                    value: bcs::to_bytes(&checkpoint.contents)?,
                },
            ],
            timestamp_ms: Some(timestamp_ms),
        };

        Ok(vec![row])
    }
}

#[async_trait::async_trait]
impl Handler for CheckpointsPipeline {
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

/// Pipeline that writes checkpoint digest -> sequence number index to the
/// `checkpoints_by_digest` table in BigTable.
pub struct CheckpointsByDigestPipeline;

#[async_trait::async_trait]
impl Processor for CheckpointsByDigestPipeline {
    const NAME: &'static str = "kvstore_checkpoints_by_digest";
    type Value = BigTableRow;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let summary = checkpoint.summary.data();
        let timestamp_ms = summary.timestamp_ms;
        let sequence_key = summary.sequence_number.to_be_bytes().to_vec();

        let row = BigTableRow {
            table: tables::checkpoints_by_digest::NAME,
            row_key: checkpoint.summary.digest().inner().to_vec(),
            cells: vec![Cell {
                column: tables::DEFAULT_COLUMN,
                value: sequence_key,
            }],
            timestamp_ms: Some(timestamp_ms),
        };

        Ok(vec![row])
    }
}

#[async_trait::async_trait]
impl Handler for CheckpointsByDigestPipeline {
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
