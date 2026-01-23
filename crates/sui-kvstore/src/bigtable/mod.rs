// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

use bytes::Bytes;

use proto::bigtable::v2::mutate_rows_request::Entry;
use proto::bigtable::v2::mutation::SetCell;
use proto::bigtable::v2::{Mutation, mutation};

pub(crate) mod client;
mod metrics;
pub(crate) mod proto;
pub(crate) mod store;
pub mod tables;

/// Build an Entry from cells. Accepts any iterator to avoid intermediate allocations.
pub fn make_entry(
    row_key: impl Into<Bytes>,
    cells: impl IntoIterator<Item = (&'static str, Bytes)>,
    timestamp_ms: Option<u64>,
) -> Entry {
    let timestamp_micros = timestamp_ms
        .map(|ms| ms.checked_mul(1000).expect("timestamp overflow") as i64)
        .unwrap_or(-1);

    Entry {
        row_key: row_key.into(),
        mutations: cells
            .into_iter()
            .map(|(col, val)| Mutation {
                mutation: Some(mutation::Mutation::SetCell(SetCell {
                    family_name: tables::FAMILY.to_string(),
                    column_qualifier: Bytes::from(col),
                    timestamp_micros,
                    value: val,
                })),
            })
            .collect(),
        idempotency: None,
    }
}
