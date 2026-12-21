// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Ordered schema migrations for the local SQLite store.

/// One schema migration.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Migration {
    pub(crate) version: i64,
    pub(crate) sql: &'static str,
}

pub(crate) const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../migrations/0001_create_messages.sql"),
    },
    Migration {
        version: 2,
        sql: include_str!("../migrations/0002_phase2_terminal.sql"),
    },
];

pub(crate) fn latest_version() -> i64 {
    MIGRATIONS.last().map_or(0, |migration| migration.version)
}

#[cfg(test)]
mod tests {
    use super::{MIGRATIONS, latest_version};

    #[test]
    fn migrations_are_ordered_and_unique() {
        let mut previous = 0;
        for migration in MIGRATIONS {
            assert!(migration.version > previous);
            assert!(!migration.sql.trim().is_empty());
            previous = migration.version;
        }
        assert_eq!(latest_version(), previous);
    }
}
