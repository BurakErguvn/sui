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

use crate::KeyValueStoreWriter as _;
use crate::TransactionData;
use crate::bigtable::store::BigTableStore;

/// Pipeline that writes transactions to BigTable.
pub struct TransactionsPipeline;

/// All transactions from a single checkpoint.
pub struct TransactionsBatch {
    pub transactions: Vec<TransactionData>,
}

#[async_trait::async_trait]
impl Processor for TransactionsPipeline {
    const NAME: &'static str = "kvstore_transactions";
    type Value = TransactionsBatch;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        let mut transactions = Vec::with_capacity(checkpoint.transactions.len());

        for tx in &checkpoint.transactions {
            let balance_changes = derive_balance_changes_2(&tx.effects, &checkpoint.object_set);
            let unchanged_loaded_runtime_objects = tx.unchanged_loaded_runtime_objects.clone();

            let transaction =
                Transaction::from_generic_sig_data(tx.transaction.clone(), tx.signatures.clone());

            transactions.push(TransactionData {
                transaction,
                effects: tx.effects.clone(),
                events: tx.events.clone(),
                checkpoint_number: checkpoint.summary.sequence_number,
                timestamp: checkpoint.summary.timestamp_ms,
                balance_changes,
                unchanged_loaded_runtime_objects,
            });
        }

        if transactions.is_empty() {
            return Ok(vec![]);
        }
        Ok(vec![TransactionsBatch { transactions }])
    }
}

#[async_trait::async_trait]
impl Handler for TransactionsPipeline {
    type Store = BigTableStore;
    type Batch = Option<TransactionsBatch>;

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
        conn.client().save_transactions(&batch.transactions).await?;
        Ok(batch.transactions.len())
    }
}
