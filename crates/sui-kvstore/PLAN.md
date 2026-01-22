# KVStore Pipeline Split - Implementation Plan

Scope: Get to deployable new writer with dual-write support.

## Overview

Split the monolithic kvstore pipeline into separate pipelines per table, add new columns, and migrate to per-pipeline watermarks. Old and new writers can run concurrently during migration.

### Key Files

- `crates/sui-kvstore/src/bigtable/client.rs` - BigTable read/write operations
- `crates/sui-kvstore/src/bigtable/store.rs` - Store trait impl, checkpoint processing
- `crates/sui-kvstore/src/lib.rs` - Traits and data types
- `crates/sui-kvstore/src/handlers/` - Pipeline handlers

### BigTable Concepts

- **Column qualifier**: e.g., `sui:tx`, `sui:ef` - different columns in same row
- **Cell**: row + column + timestamp - each cell independently versioned
- **Row key**: primary key for the table

---

## Task 1: Add New Column Constants and Update Types

**Goal**: Add column qualifier constants and update data types for new schema.

**Files to modify**:

- `crates/sui-kvstore/src/bigtable/client.rs`
- `crates/sui-kvstore/src/lib.rs`

**Steps**:

1. Add new column qualifier constants in `client.rs` after line 67:

   ```rust
   const TRANSACTION_DATA_COLUMN_QUALIFIER: &str = "txd";
   const SIGNATURES_COLUMN_QUALIFIER: &str = "sigs";
   const BALANCE_CHANGES_COLUMN_QUALIFIER: &str = "balance_changes";
   const UNCHANGED_LOADED_RUNTIME_OBJECTS_COLUMN_QUALIFIER: &str = "unchanged_loaded_runtime_objects";
   const EPOCH_START_COLUMN_QUALIFIER: &str = "start";
   const EPOCH_END_COLUMN_QUALIFIER: &str = "end";
   const OBJECT_TYPES_TABLE: &str = "object_types";
   const WATERMARKS_TABLE: &str = "watermarks";
   ```

2. Update `TransactionData` struct in `lib.rs` to include new fields:

   ```rust
   pub balance_changes: Vec<BalanceChange>,
   pub unchanged_loaded_runtime_objects: Vec<ObjectKey>,
   ```

3. Add necessary imports for `BalanceChange` and `ObjectKey` types.

---

## Task 2: Update Transaction Write Path

**Goal**: Write new transaction columns alongside existing `sui:tx` column.

**Files to modify**:

- `crates/sui-kvstore/src/bigtable/client.rs`

**Steps**:

1. Update `save_transactions()` (around line 103) to write additional columns:
   - Keep `sui:tx` for backwards compat
   - Add `sui:txd` - TransactionData without signatures
   - Add `sui:sigs` - Vec<GenericSignature>
   - Add `sui:balance_changes` - Vec<BalanceChange>
   - Add `sui:unchanged_loaded_runtime_objects` - Vec<ObjectKey>

2. To split the Transaction type (`Envelope<SenderSignedData, EmptySignInfo>`):
   - `SenderSignedData` contains `SenderSignedTransaction` with `intent_message` and `tx_signatures`
   - Write `intent_message.value` (TransactionData) to `sui:txd`
   - Write `tx_signatures` to `sui:sigs`

---

## Task 3: Update Checkpoint Processing for New Fields

**Goal**: Compute balance_changes and extract unchanged_loaded_runtime_objects during checkpoint processing.

**Files to modify**:

- `crates/sui-kvstore/src/bigtable/store.rs`
- `crates/sui-kvstore/src/handlers/kvstore.rs`

**Steps**:

1. Update `handlers/kvstore.rs` to use the new `Checkpoint` type directly instead of downconverting to `CheckpointData`. The new type has `unchanged_loaded_runtime_objects`.

2. In `store.rs` `process_checkpoint()`, compute `balance_changes`:

   ```rust
   use sui_types::balance_change::derive_balance_changes_2;
   let balance_changes = derive_balance_changes_2(&effects, &objects);
   ```

3. Extract `unchanged_loaded_runtime_objects` from checkpoint transaction data.

4. Pass these fields through to `save_transactions()`.

---

## Task 4: Add object_types Table Write Path

**Goal**: Write to new object_types table during checkpoint processing.

**Files to modify**:

- `crates/sui-kvstore/src/bigtable/client.rs`
- `crates/sui-kvstore/src/bigtable/store.rs`

**Steps**:

1. Add `save_object_types()` method in client.rs:

   ```rust
   async fn save_object_types(&mut self, types: &[(ObjectID, ObjectType)], timestamp_ms: TimestampMs) -> Result<()>
   ```

   - Row key: ObjectID bytes
   - Column: `sui:` -> bcs(ObjectType)

2. In `process_checkpoint()`, extract object types from output_objects and call `save_object_types()`.

---

## Task 6: Split Epochs Table into Start/End Columns

**Goal**: Write epoch start and end data to separate columns.

**Files to modify**:

- `crates/sui-kvstore/src/bigtable/client.rs`
- `crates/sui-kvstore/src/bigtable/store.rs`

**Steps**:

1. Add `save_epoch_start()` method that writes to `sui:start` column.

2. Add `save_epoch_end()` method that writes to `sui:end` column.
   - This removes the read-modify-write pattern in store.rs:86-100
   - Just write end data directly, no need to read previous epoch first

3. Keep `save_epoch()` writing old format for backwards compat.

4. Update `process_checkpoint()` to use new methods:
   - Call `save_epoch_start()` for new epoch
   - Call `save_epoch_end()` for previous epoch
   - Also call `save_epoch()` for backwards compat

---

## Task 7: Add Watermarks Table

**Goal**: Create new watermarks table with per-pipeline tracking.

**Files to modify**:

- `crates/sui-kvstore/src/bigtable/client.rs`
- `crates/sui-kvstore/src/bigtable/store.rs`

**Steps**:

1. Add watermark methods in client.rs:

   ```rust
   async fn get_pipeline_watermark(&mut self, pipeline: &str) -> Result<Option<CommitterWatermark>>
   async fn set_pipeline_watermark(&mut self, pipeline: &str, watermark: CommitterWatermark, task: Option<&str>) -> Result<()>
   ```

   - Row key: pipeline name as bytes
   - Columns: `sui:watermark` -> CommitterWatermark, `sui:task` -> task name

2. Update `Connection` trait impl in store.rs to use pipeline-specific watermarks.

3. In `init_watermark()`, if new watermark doesn't exist for pipeline, populate from old watermark table.

---

## Task 8: Split Into Separate Pipeline Handlers

**Goal**: Create separate pipeline handlers for each table.

**Files to modify**:

- `crates/sui-kvstore/src/handlers/mod.rs`
- `crates/sui-kvstore/src/handlers/` (new files)

**Steps**:

1. Create separate handler files:
   - `objects.rs` - ObjectsPipeline
   - `transactions.rs` - TransactionsPipeline
   - `checkpoints.rs` - CheckpointsPipeline
   - `object_types.rs` - ObjectTypesPipeline
   - `epochs_start.rs` - EpochStartPipeline
   - `epochs_end.rs` - EpochEndPipeline
   - `epochs_legacy.rs` - EpochLegacyPipeline (writes old format for backwards compat)

2. Each pipeline implements `Processor` and `Handler` traits.

3. Each pipeline uses its own watermark via the pipeline name passed to Connection methods.

4. Update `mod.rs` to export all pipelines.

5. Update binary to register all pipelines.

---

## Deployment Notes

- Old and new writers can run concurrently - writes are idempotent
- Old watermark table continues to be updated by old writers
- New watermark table tracks per-pipeline progress
- Once deployed, new writer takes over and old watermark stops being updated
