// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use sui_indexer_alt_framework::pipeline::Processor;
use sui_indexer_alt_framework::pipeline::concurrent::BatchStatus;
use sui_indexer_alt_framework::pipeline::concurrent::Handler;
use sui_indexer_alt_framework_store_traits::Store;
use sui_types::full_checkpoint_content::Checkpoint;

use crate::BigTableRow;
use crate::bigtable::store::BigTableStore;

/// Generic wrapper that implements `concurrent::Handler` for any `Processor<Value = BigTableRow>`.
///
/// This adapter wraps a `Processor` and provides the common batching and commit logic
/// for writing pre-serialized rows to BigTable. Individual pipelines only need to
/// implement `Processor` with their serialization logic.
///
/// # Example
///
/// ```ignore
/// // Define a processor with just the serialization logic
/// struct MyPipeline;
///
/// impl Processor for MyPipeline {
///     const NAME: &'static str = "my_pipeline";
///     type Value = BigTableRow;
///
///     async fn process(&self, checkpoint: &Arc<Checkpoint>) -> Result<Vec<Self::Value>> {
///         // ... serialization logic ...
///     }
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
    P: Processor<Value = BigTableRow>,
{
    pub fn new(processor: P) -> Self {
        Self { processor }
    }
}

#[async_trait::async_trait]
impl<P> Processor for BigTableHandler<P>
where
    P: Processor<Value = BigTableRow> + Send + Sync,
{
    const NAME: &'static str = P::NAME;
    const FANOUT: usize = P::FANOUT;
    type Value = BigTableRow;

    async fn process(&self, checkpoint: &Arc<Checkpoint>) -> anyhow::Result<Vec<Self::Value>> {
        self.processor.process(checkpoint).await
    }
}

#[async_trait::async_trait]
impl<P> Handler for BigTableHandler<P>
where
    P: Processor<Value = BigTableRow> + Send + Sync,
{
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
