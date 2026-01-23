// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

//! Types for pre-serialized BigTable rows.

use bytes::Bytes;

use crate::bigtable::proto::bigtable::v2::mutate_rows_request::Entry;
use crate::bigtable::proto::bigtable::v2::mutation::SetCell;
use crate::bigtable::proto::bigtable::v2::{Mutation, mutation};
use crate::bigtable::tables;

/// A single cell within a BigTable row.
pub struct Cell {
    pub column: &'static str,
    pub value: Bytes,
}

/// A complete row ready to be written to BigTable.
pub struct BigTableRow {
    pub row_key: Vec<u8>,
    pub cells: Vec<Cell>,
    pub timestamp_ms: Option<u64>,
}

impl BigTableRow {
    pub fn size(&self) -> usize {
        self.row_key.len() + self.cells.iter().map(|c| c.value.len()).sum::<usize>()
    }

    /// Convert to a proto Entry. Call this in process() to parallelize the work.
    pub fn into_entry(self) -> BigTableEntry {
        let byte_size = self.size();
        let timestamp_micros = self
            .timestamp_ms
            .map(|ms| ms.checked_mul(1000).expect("timestamp overflow") as i64)
            .unwrap_or(-1);

        let mutations = self
            .cells
            .into_iter()
            .map(|cell| Mutation {
                mutation: Some(mutation::Mutation::SetCell(SetCell {
                    family_name: tables::FAMILY.to_string(),
                    column_qualifier: Bytes::from(cell.column),
                    timestamp_micros,
                    value: cell.value,
                })),
            })
            .collect();

        BigTableEntry {
            entry: Entry {
                row_key: Bytes::from(self.row_key),
                mutations,
                idempotency: None,
            },
            byte_size,
        }
    }
}

/// Pre-built BigTable entry ready for batching.
/// Built from BigTableRow in process() where work is parallelized.
pub struct BigTableEntry {
    pub(crate) entry: Entry,
    pub(crate) byte_size: usize,
}

impl BigTableEntry {
    pub fn row_key(&self) -> &[u8] {
        &self.entry.row_key
    }

    pub fn byte_size(&self) -> usize {
        self.byte_size
    }

    pub fn mutation_count(&self) -> usize {
        self.entry.mutations.len()
    }
}
