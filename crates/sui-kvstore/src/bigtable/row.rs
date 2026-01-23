// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

//! Types for pre-serialized BigTable rows.

/// A single cell within a BigTable row.
pub struct Cell {
    pub column: &'static str,
    pub value: Vec<u8>,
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
}
