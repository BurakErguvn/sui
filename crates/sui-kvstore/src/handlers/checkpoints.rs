// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use bytes::Bytes;
use sui_indexer_alt_framework::pipeline::Processor;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::BigTableEntry;
use crate::BigTableRow;
use crate::Cell;
use crate::handlers::BigTableProcessor;
use crate::tables;

/// Pipeline that writes checkpoint summaries to the `checkpoints` table in BigTable.
/// Wrap with `BigTableHandler` for the full `concurrent::Handler` implementation.
pub struct CheckpointsPipeline;

#[async_trait::async_trait]
impl Processor for CheckpointsPipeline {
    const NAME: &'static str = "kvstore_checkpoints";
    type Value = BigTableEntry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let summary = checkpoint.summary.data();
        let signatures = checkpoint.summary.auth_sig();
        let timestamp_ms = summary.timestamp_ms;
        let sequence_key = summary.sequence_number.to_be_bytes().to_vec();

        use tables::checkpoints::col as cp;

        let entry = BigTableRow {
            row_key: sequence_key,
            cells: vec![
                Cell {
                    column: cp::SUMMARY,
                    value: Bytes::from(bcs::to_bytes(summary)?),
                },
                Cell {
                    column: cp::SIGNATURES,
                    value: Bytes::from(bcs::to_bytes(signatures)?),
                },
                Cell {
                    column: cp::CONTENTS,
                    value: Bytes::from(bcs::to_bytes(&checkpoint.contents)?),
                },
            ],
            timestamp_ms: Some(timestamp_ms),
        }
        .into_entry();

        Ok(vec![entry])
    }
}

impl BigTableProcessor for CheckpointsPipeline {
    const TABLE: &'static str = tables::checkpoints::NAME;
}

/// Pipeline that writes checkpoint digest -> sequence number index to the
/// `checkpoints_by_digest` table in BigTable.
/// Wrap with `BigTableHandler` for the full `concurrent::Handler` implementation.
pub struct CheckpointsByDigestPipeline;

#[async_trait::async_trait]
impl Processor for CheckpointsByDigestPipeline {
    const NAME: &'static str = "kvstore_checkpoints_by_digest";
    type Value = BigTableEntry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let summary = checkpoint.summary.data();
        let timestamp_ms = summary.timestamp_ms;
        let sequence_key = summary.sequence_number.to_be_bytes().to_vec();

        let entry = BigTableRow {
            row_key: checkpoint.summary.digest().inner().to_vec(),
            cells: vec![Cell {
                column: tables::DEFAULT_COLUMN,
                value: Bytes::from(sequence_key),
            }],
            timestamp_ms: Some(timestamp_ms),
        }
        .into_entry();

        Ok(vec![entry])
    }
}

impl BigTableProcessor for CheckpointsByDigestPipeline {
    const TABLE: &'static str = tables::checkpoints_by_digest::NAME;
}
