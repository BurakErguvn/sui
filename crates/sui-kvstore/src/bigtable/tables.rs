// Copyright (c) Mysten Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

//! Table and column definitions for BigTable schema.

/// Column family name used by all tables.
pub const FAMILY: &str = "sui";
/// Default column qualifier (empty string) used by several tables.
pub const DEFAULT_COLUMN: &str = "";

pub mod objects {
    pub const NAME: &str = "objects";
    // Uses DEFAULT_COLUMN only
}

pub mod object_types {
    pub const NAME: &str = "object_types";
    // Uses DEFAULT_COLUMN only
}

pub mod transactions {
    pub const NAME: &str = "transactions";
    pub mod col {
        pub const EFFECTS: &str = "ef";
        pub const EVENTS: &str = "ev";
        pub const TIMESTAMP: &str = "ts";
        pub const CHECKPOINT_NUMBER: &str = "cn";
        pub const DATA: &str = "td";
        pub const SIGNATURES: &str = "sg";
        pub const BALANCE_CHANGES: &str = "bc";
        pub const UNCHANGED_LOADED: &str = "ul";
        /// Deprecated: Full Transaction (data+sigs combined). Use DATA+SIGNATURES instead.
        pub const TX: &str = "tx";
    }
}

pub mod checkpoints {
    pub const NAME: &str = "checkpoints";
    pub mod col {
        pub const SUMMARY: &str = "s";
        pub const SIGNATURES: &str = "sg";
        pub const CONTENTS: &str = "c";
    }
}

pub mod checkpoints_by_digest {
    pub const NAME: &str = "checkpoints_by_digest";
    // Uses DEFAULT_COLUMN only
}

pub mod epochs {
    pub const NAME: &str = "epochs";
    pub mod col {
        // Note: DEFAULT_COLUMN stores full EpochInfo for backwards compat.
        // New code should use START/END for incremental writes.
        pub const START: &str = "start";
        pub const END: &str = "end";
    }
}

pub mod watermarks {
    pub const NAME: &str = "watermarks";
    pub mod col {
        pub const WATERMARK: &str = "w";
    }
}

/// Deprecated: Legacy watermark tables, replaced by per-pipeline watermarks table.
pub mod watermark_legacy {
    /// Stores checkpoint numbers as row keys (scan to find latest).
    pub const NAME: &str = "watermark";
}

/// Deprecated: Legacy watermark table with single row.
pub mod watermark_alt_legacy {
    /// Stores checkpoint number at row key [0] (single read).
    pub const NAME: &str = "watermark_alt";
}
