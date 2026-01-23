// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use bytes::Bytes;
use sui_indexer_alt_framework::pipeline::Processor;
use sui_types::balance_change::derive_balance_changes_2;
use sui_types::full_checkpoint_content::Checkpoint;
use sui_types::transaction::Transaction;

use crate::bigtable::make_entry;
use crate::bigtable::proto::bigtable::v2::mutate_rows_request::Entry;
use crate::handlers::BigTableProcessor;
use crate::tables;

/// Pipeline that writes transactions to BigTable.
/// Wrap with `BigTableHandler` for the full `concurrent::Handler` implementation.
pub struct TransactionsPipeline;

#[async_trait::async_trait]
impl Processor for TransactionsPipeline {
    const NAME: &'static str = "kvstore_transactions";
    type Value = Entry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let timestamp_ms = checkpoint.summary.timestamp_ms;
        let checkpoint_number = checkpoint.summary.sequence_number;
        let mut entries = Vec::with_capacity(checkpoint.transactions.len());

        for tx in &checkpoint.transactions {
            let balance_changes = derive_balance_changes_2(&tx.effects, &checkpoint.object_set);
            let transaction =
                Transaction::from_generic_sig_data(tx.transaction.clone(), tx.signatures.clone());

            use tables::transactions::col;

            let entry = make_entry(
                transaction.digest().inner().to_vec(),
                [
                    // Deprecated: full transaction for backwards compat (use DATA+SIGNATURES)
                    (col::TX, Bytes::from(bcs::to_bytes(&transaction)?)),
                    (col::EFFECTS, Bytes::from(bcs::to_bytes(&tx.effects)?)),
                    (col::EVENTS, Bytes::from(bcs::to_bytes(&tx.events)?)),
                    (col::TIMESTAMP, Bytes::from(bcs::to_bytes(&timestamp_ms)?)),
                    (
                        col::CHECKPOINT_NUMBER,
                        Bytes::from(bcs::to_bytes(&checkpoint_number)?),
                    ),
                    (
                        col::DATA,
                        Bytes::from(bcs::to_bytes(&transaction.data().intent_message().value)?),
                    ),
                    (
                        col::SIGNATURES,
                        Bytes::from(bcs::to_bytes(transaction.data().tx_signatures())?),
                    ),
                    (
                        col::BALANCE_CHANGES,
                        Bytes::from(bcs::to_bytes(&balance_changes)?),
                    ),
                    (
                        col::UNCHANGED_LOADED,
                        Bytes::from(bcs::to_bytes(&tx.unchanged_loaded_runtime_objects)?),
                    ),
                ],
                Some(timestamp_ms),
            );

            entries.push(entry);
        }

        Ok(entries)
    }
}

impl BigTableProcessor for TransactionsPipeline {
    const TABLE: &'static str = tables::transactions::NAME;
    const FANOUT: usize = 100;
}
