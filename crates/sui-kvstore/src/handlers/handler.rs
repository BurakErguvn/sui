// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::collections::BTreeMap;
use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::bigtable::row::BigTableEntry;
use crate::bigtable::store::BigTableStore;

/// Batch of pre-built BigTable entries with size tracking for payload-aware batching.
/// Uses BTreeMap for automatic deduplication by row_key.
#[derive(Default)]
pub struct BigTableBatch {
    pub entries: BTreeMap<Vec<u8>, BigTableEntry>,
    pub total_bytes: usize,
    pub total_mutations: usize,
}

/// Extension of `Processor` that specifies a BigTable table name.
pub trait BigTableProcessor: Processor<Value = BigTableEntry> {
    /// The BigTable table to write rows to.
    const TABLE: &'static str;
}

/// Generic wrapper that implements `concurrent::Handler` for any `BigTableProcessor`.
///
/// This adapter wraps a `BigTableProcessor` and provides the common batching and commit logic
/// for writing pre-built entries to BigTable. Individual pipelines implement `BigTableProcessor`
/// and call `BigTableRow::into_entry()` in `process()` to parallelize serialization work.
///
/// # Example
///
/// ```ignore
/// // Define a processor with serialization logic
/// struct MyPipeline;
///
/// impl Processor for MyPipeline {
///     const NAME: &'static str = "my_pipeline";
///     type Value = BigTableEntry;
///
///     async fn process(&self, checkpoint: &Arc<Checkpoint>) -> Result<Vec<Self::Value>> {
///         let row = BigTableRow { ... };
///         Ok(vec![row.into_entry()])  // Convert to entry in process() for parallelism
///     }
/// }
///
/// impl BigTableProcessor for MyPipeline {
///     const TABLE: &'static str = "my_table";
/// }
///
/// // Wrap it to get a full Handler
/// let handler = BigTableHandler::new(MyPipeline);
/// indexer.concurrent_pipeline(handler, config).await?;
/// ```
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
    const FANOUT: usize = P::FANOUT;
    type Value = BigTableEntry;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        self.processor.process(checkpoint).await
    }
}

/// Maximum payload size per batch (200 MB, under BigTable's 256 MB limit).
const MAX_PAYLOAD_BYTES: usize = 200 * 1024 * 1024;

/// Maximum mutations per batch (50k, under BigTable's 100k limit).
const MAX_MUTATIONS: usize = 50_000;

#[async_trait::async_trait]
impl<P> Handler for BigTableHandler<P>
where
    P: BigTableProcessor + Send + Sync,
{
    type Store = BigTableStore;
    type Batch = BigTableBatch;

    fn batch(
        &self,
        batch: &mut Self::Batch,
        values: &mut std::vec::IntoIter<Self::Value>,
    ) -> BatchStatus {
        for entry in values {
            batch.total_bytes += entry.byte_size();
            batch.total_mutations += entry.mutation_count();
            batch.entries.insert(entry.row_key().to_vec(), entry);
        }

        if batch.total_bytes >= MAX_PAYLOAD_BYTES || batch.total_mutations >= MAX_MUTATIONS {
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
        if batch.entries.is_empty() {
            return Ok(0);
        }
        let count = batch.entries.len();
        let entries = batch.entries.values().map(|e| e.entry.clone()).collect();
        conn.client().write_entries(P::TABLE, entries).await?;
        Ok(count)
    }
}
