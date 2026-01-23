// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::RwLock;

use bytes::Bytes;
use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::bigtable::client::PartialWriteError;
use crate::bigtable::proto::bigtable::v2::mutate_rows_request::Entry;
use crate::bigtable::store::BigTableStore;

/// Batch of BigTable entries.
/// Uses BTreeMap for automatic deduplication by row_key.
/// Uses RwLock for interior mutability so we can remove succeeded entries on partial write failures.
#[derive(Default)]
pub struct BigTableBatch {
    pub entries: RwLock<BTreeMap<Bytes, Entry>>,
    pub total_mutations: RwLock<usize>,
}

/// Extension of `Processor` that specifies a BigTable table name.
pub trait BigTableProcessor: Processor<Value = Entry> {
    /// The BigTable table to write rows to.
    const TABLE: &'static str;

    /// How much concurrency to use when processing checkpoint data (default: 10).
    const FANOUT: usize = 10;

    /// Minimum rows before eager commit (default: 50).
    const MIN_EAGER_ROWS: usize = 50;
}

/// Generic wrapper that implements `concurrent::Handler` for any `BigTableProcessor`.
///
/// This adapter wraps a `BigTableProcessor` and provides the common batching and commit logic
/// for writing entries to BigTable. Individual pipelines implement `BigTableProcessor`
/// and build entries directly in `process()` using `make_entry()`.
pub struct BigTableHandler<P> {
    processor: P,
}

impl<P> BigTableHandler<P>
where
    P: BigTableProcessor,
{
    pub fn new(processor: P) -> Self {
        Self { processor }
    }
}

#[async_trait::async_trait]
impl<P> Processor for BigTableHandler<P>
where
    P: BigTableProcessor + Send + Sync,
{
    const NAME: &'static str = P::NAME;
    const FANOUT: usize = <P as BigTableProcessor>::FANOUT;
    type Value = Entry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        self.processor.process(checkpoint).await
    }
}

/// Maximum mutations per batch (BigTable's hard limit is 100k).
const MAX_MUTATIONS: usize = 100_000;

#[async_trait::async_trait]
impl<P> Handler for BigTableHandler<P>
where
    P: BigTableProcessor + Send + Sync,
{
    type Store = BigTableStore;
    type Batch = BigTableBatch;

    const MIN_EAGER_ROWS: usize = P::MIN_EAGER_ROWS;

    fn batch(
        &self,
        batch: &mut Self::Batch,
        values: &mut std::vec::IntoIter<Self::Value>,
    ) -> BatchStatus {
        let mut entries = batch.entries.write().unwrap();
        let mut total_mutations = batch.total_mutations.write().unwrap();

        for entry in values {
            *total_mutations += entry.mutations.len();
            entries.insert(entry.row_key.clone(), entry);

            if *total_mutations >= MAX_MUTATIONS {
                return BatchStatus::Ready;
            }
        }

        BatchStatus::Pending
    }

    async fn commit<'a>(
        &self,
        batch: &Self::Batch,
        conn: &mut <Self::Store as Store>::Connection<'a>,
    ) -> anyhow::Result<usize> {
        let entries_to_write: Vec<Entry> = {
            let entries = batch.entries.read().unwrap();
            if entries.is_empty() {
                return Ok(0);
            }
            entries.values().cloned().collect()
        };
        let count = entries_to_write.len();

        match conn
            .client()
            .write_entries(P::TABLE, entries_to_write)
            .await
        {
            Ok(()) => Ok(count),
            Err(e) => {
                if let Some(partial) = e.downcast_ref::<PartialWriteError>() {
                    let mut entries = batch.entries.write().unwrap();
                    for key in &partial.succeeded_keys {
                        entries.remove(key);
                    }
                }
                Err(e)
            }
        }
    }
}
