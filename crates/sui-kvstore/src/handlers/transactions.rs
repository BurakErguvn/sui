// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use bytes::Bytes;
use sui_indexer_alt_framework::pipeline::Processor;
use sui_types::balance_change::derive_balance_changes_2;
use sui_types::full_checkpoint_content::Checkpoint;
use sui_types::transaction::Transaction;

use crate::BigTableEntry;
use crate::BigTableRow;
use crate::Cell;
use crate::handlers::BigTableProcessor;
use crate::tables;

/// Pipeline that writes transactions to BigTable.
/// Wrap with `BigTableHandler` for the full `concurrent::Handler` implementation.
pub struct TransactionsPipeline;

#[async_trait::async_trait]
impl Processor for TransactionsPipeline {
    const NAME: &'static str = "kvstore_transactions";
    type Value = BigTableEntry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let timestamp_ms = checkpoint.summary.timestamp_ms;
        let checkpoint_number = checkpoint.summary.sequence_number;
        let mut entries = Vec::with_capacity(checkpoint.transactions.len());

        for tx in &checkpoint.transactions {
            let balance_changes = derive_balance_changes_2(&tx.effects, &checkpoint.object_set);
            let transaction =
                Transaction::from_generic_sig_data(tx.transaction.clone(), tx.signatures.clone());

            use tables::transactions::col;
            let cells = vec![
                // Deprecated: full transaction for backwards compat (use DATA+SIGNATURES)
                Cell {
                    column: col::TX,
                    value: Bytes::from(bcs::to_bytes(&transaction)?),
                },
                Cell {
                    column: col::EFFECTS,
                    value: Bytes::from(bcs::to_bytes(&tx.effects)?),
                },
                Cell {
                    column: col::EVENTS,
                    value: Bytes::from(bcs::to_bytes(&tx.events)?),
                },
                Cell {
                    column: col::TIMESTAMP,
                    value: Bytes::from(bcs::to_bytes(&timestamp_ms)?),
                },
                Cell {
                    column: col::CHECKPOINT_NUMBER,
                    value: Bytes::from(bcs::to_bytes(&checkpoint_number)?),
                },
                Cell {
                    column: col::DATA,
                    value: Bytes::from(bcs::to_bytes(&transaction.data().intent_message().value)?),
                },
                Cell {
                    column: col::SIGNATURES,
                    value: Bytes::from(bcs::to_bytes(transaction.data().tx_signatures())?),
                },
                Cell {
                    column: col::BALANCE_CHANGES,
                    value: Bytes::from(bcs::to_bytes(&balance_changes)?),
                },
                Cell {
                    column: col::UNCHANGED_LOADED,
                    value: Bytes::from(bcs::to_bytes(&tx.unchanged_loaded_runtime_objects)?),
                },
            ];

            entries.push(
                BigTableRow {
                    row_key: transaction.digest().inner().to_vec(),
                    cells,
                    timestamp_ms: Some(timestamp_ms),
                }
                .into_entry(),
            );
        }

        Ok(entries)
    }
}

impl BigTableProcessor for TransactionsPipeline {
    const TABLE: &'static str = tables::transactions::NAME;
}
