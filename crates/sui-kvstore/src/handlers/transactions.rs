// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::balance_change::derive_balance_changes_2;
use sui_types::full_checkpoint_content::Checkpoint;
use sui_types::transaction::Transaction;

use crate::BigTableRow;
use crate::Cell;
use crate::bigtable::store::BigTableStore;
use crate::tables;

/// Pipeline that writes transactions to BigTable.
pub struct TransactionsPipeline;

#[async_trait::async_trait]
impl Processor for TransactionsPipeline {
    const NAME: &'static str = "kvstore_transactions";
    type Value = BigTableRow;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let timestamp_ms = checkpoint.summary.timestamp_ms;
        let checkpoint_number = checkpoint.summary.sequence_number;
        let mut rows = Vec::with_capacity(checkpoint.transactions.len());

        for tx in &checkpoint.transactions {
            let balance_changes = derive_balance_changes_2(&tx.effects, &checkpoint.object_set);
            let transaction =
                Transaction::from_generic_sig_data(tx.transaction.clone(), tx.signatures.clone());

            use tables::transactions::col;
            let cells = vec![
                // Deprecated: full transaction for backwards compat (use DATA+SIGNATURES)
                Cell {
                    column: col::TX,
                    value: bcs::to_bytes(&transaction)?,
                },
                Cell {
                    column: col::EFFECTS,
                    value: bcs::to_bytes(&tx.effects)?,
                },
                Cell {
                    column: col::EVENTS,
                    value: bcs::to_bytes(&tx.events)?,
                },
                Cell {
                    column: col::TIMESTAMP,
                    value: bcs::to_bytes(&timestamp_ms)?,
                },
                Cell {
                    column: col::CHECKPOINT_NUMBER,
                    value: bcs::to_bytes(&checkpoint_number)?,
                },
                Cell {
                    column: col::DATA,
                    value: bcs::to_bytes(&transaction.data().intent_message().value)?,
                },
                Cell {
                    column: col::SIGNATURES,
                    value: bcs::to_bytes(transaction.data().tx_signatures())?,
                },
                Cell {
                    column: col::BALANCE_CHANGES,
                    value: bcs::to_bytes(&balance_changes)?,
                },
                Cell {
                    column: col::UNCHANGED_LOADED,
                    value: bcs::to_bytes(&tx.unchanged_loaded_runtime_objects)?,
                },
            ];

            rows.push(BigTableRow {
                table: tables::transactions::NAME,
                row_key: transaction.digest().inner().to_vec(),
                cells,
                timestamp_ms: Some(timestamp_ms),
            });
        }

        Ok(rows)
    }
}

#[async_trait::async_trait]
impl Handler for TransactionsPipeline {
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
