// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

//! New kvstore binary using sui-indexer-alt-framework.
//!
//! This binary uses per-table pipelines with individual watermarks, enabling
//! independent progress tracking and dual-write support during migration.

use std::time::Duration;

use anyhow::Result;
use clap::Parser;
use sui_indexer_alt_framework::Indexer;
use sui_indexer_alt_framework::IndexerArgs;
use sui_indexer_alt_framework::ingestion::ClientArgs;
use sui_indexer_alt_framework::ingestion::IngestionConfig;
use sui_indexer_alt_framework::pipeline::CommitterConfig;
use sui_indexer_alt_framework::pipeline::concurrent::ConcurrentConfig;
use sui_indexer_alt_metrics::MetricsArgs;
use sui_kvstore::BigTableClient;
use sui_kvstore::BigTableHandler;
use sui_kvstore::BigTableStore;
use sui_kvstore::CheckpointsByDigestPipeline;
use sui_kvstore::CheckpointsPipeline;
use sui_kvstore::EpochEndPipeline;
use sui_kvstore::EpochLegacyPipeline;
use sui_kvstore::EpochStartPipeline;
use sui_kvstore::ObjectTypesPipeline;
use sui_kvstore::ObjectsPipeline;
use sui_kvstore::TransactionsPipeline;
use telemetry_subscribers::TelemetryConfig;
use tracing::info;

#[derive(Parser)]
#[command(name = "sui-kvstore-alt")]
#[command(about = "KVStore indexer using sui-indexer-alt-framework")]
struct Args {
    /// BigTable instance ID (e.g., "projects/myproject/instances/myinstance")
    instance_id: String,

    /// Number of concurrent checkpoint writes
    #[arg(long, default_value = "10")]
    write_concurrency: usize,

    /// Interval between watermark updates
    #[arg(long, default_value = "1m", value_parser = humantime::parse_duration)]
    watermark_interval: Duration,

    /// BigTable app profile ID
    #[arg(long)]
    app_profile_id: Option<String>,

    /// Maximum number of checkpoints to fetch concurrently
    #[arg(long, default_value = "200")]
    ingest_concurrency: usize,

    /// Maximum size of checkpoint backlog across all workers
    #[arg(long, default_value = "5000")]
    checkpoint_buffer_size: usize,

    #[command(flatten)]
    metrics_args: MetricsArgs,

    #[command(flatten)]
    client_args: ClientArgs,

    #[command(flatten)]
    indexer_args: IndexerArgs,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Install ring as the default rustls crypto provider. Required because hyper-rustls
    // (via gcp_auth) enables aws-lc-rs by default, and we also use ring elsewhere.
    // With both providers compiled in, rustls can't auto-detect which to use.
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    let _guard = TelemetryConfig::new().with_env().init();

    let args = Args::parse();

    info!("Starting sui-kvstore-alt indexer");
    info!(instance_id = %args.instance_id);

    let client = BigTableClient::new_remote(
        args.instance_id,
        false, // write mode
        None,
        "sui-kvstore-alt".to_string(),
        None,
        args.app_profile_id,
    )
    .await?;

    let store = BigTableStore::new(client);

    let registry = prometheus::Registry::new_custom(Some("kvstore_alt".into()), None)?;
    let metrics_service =
        sui_indexer_alt_metrics::MetricsService::new(args.metrics_args, registry.clone());

    let mut indexer = Indexer::new(
        store,
        args.indexer_args,
        args.client_args,
        IngestionConfig {
            ingest_concurrency: args.ingest_concurrency,
            checkpoint_buffer_size: args.checkpoint_buffer_size,
            ..Default::default()
        },
        None,
        &registry,
    )
    .await?;

    let config = ConcurrentConfig {
        committer: CommitterConfig {
            write_concurrency: args.write_concurrency,
            watermark_interval_ms: args.watermark_interval.as_millis() as u64,
            ..Default::default()
        },
        ..Default::default()
    };

    indexer
        .concurrent_pipeline(BigTableHandler::new(CheckpointsPipeline), config.clone())
        .await?;
    indexer
        .concurrent_pipeline(
            BigTableHandler::new(CheckpointsByDigestPipeline),
            config.clone(),
        )
        .await?;
    indexer
        .concurrent_pipeline(BigTableHandler::new(TransactionsPipeline), config.clone())
        .await?;
    indexer
        .concurrent_pipeline(BigTableHandler::new(ObjectsPipeline), config.clone())
        .await?;
    indexer
        .concurrent_pipeline(BigTableHandler::new(ObjectTypesPipeline), config.clone())
        .await?;
    indexer
        .concurrent_pipeline(BigTableHandler::new(EpochStartPipeline), config.clone())
        .await?;
    indexer
        .concurrent_pipeline(BigTableHandler::new(EpochEndPipeline), config.clone())
        .await?;

    // DEPRECATED. Delete after migrating readers to new columns.
    // EpochLegacyPipeline has its own Handler impl due to read-modify-write pattern.
    indexer
        .concurrent_pipeline(EpochLegacyPipeline, config)
        .await?;

    info!("Indexer created with {} pipelines", 8);

    let metrics_handle = metrics_service.run().await?;
    let service = indexer.run().await?;
    service.attach(metrics_handle).main().await?;

    Ok(())
}
