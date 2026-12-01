//! Undoing the latest migration, so that the release before it opens the
//! database again without restoring a copy (see “Upgrading and rolling back”
//! in `docs/architecture.md`).
//!
//! Only a migration with a script under `rollbacks/<dialect>/` can be
//! undone, and only while it is the latest one applied. The script and the
//! removal of its row from `_sqlx_migrations` run in one transaction:
//! either the schema is back where it was and the release before it opens
//! it, or nothing changed.

use std::fmt;

use ceiba_identity::application::ports::StorageError;

/// Why a migration was not undone. Neither the migrations applied nor their
/// data changed. In SQLite the journal mode may be left as `DELETE` when
/// setting WAL again failed; the app sets WAL again when it opens the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoMigrationError {
    /// No script undoes that migration.
    NotUndoable {
        version: i64,
    },
    /// That migration is not applied to this database.
    NotApplied {
        version: i64,
    },
    /// A later migration is applied: it has to be undone first.
    NotTheLatest {
        version: i64,
        latest: i64,
    },
    /// The migration applied with that number is not the one this release
    /// knows: undoing it with this script could leave anything behind.
    Unknown {
        version: i64,
    },
    /// Something else has the database open (a server, of any version, or
    /// any other connection): every instance has to be stopped first.
    InUse {
        connections: i64,
    },
    Storage(StorageError),
}

impl fmt::Display for UndoMigrationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotUndoable { version } => {
                write!(formatter, "migration {version} cannot be undone")
            }
            Self::NotApplied { version } => {
                write!(formatter, "migration {version} is not applied")
            }
            Self::NotTheLatest { version, latest } => write!(
                formatter,
                "migration {version} is not the latest one applied ({latest} is): \
                 undo that one first"
            ),
            Self::Unknown { version } => write!(
                formatter,
                "the migration {version} applied to this database is not the one this \
                 release knows"
            ),
            Self::InUse { connections } => write!(
                formatter,
                "{connections} other connection(s) are open on the database: \
                 stop every instance and close them first"
            ),
            Self::Storage(error) => write!(formatter, "{}", error.message),
        }
    }
}

impl std::error::Error for UndoMigrationError {}

/// The script that undoes a migration of a dialect, if there is one.
pub(crate) fn script(rollbacks: &[(i64, &'static str)], version: i64) -> Option<&'static str> {
    rollbacks
        .iter()
        .find(|(known, _)| *known == version)
        .map(|(_, script)| *script)
}

/// Checks that `version` can be undone: it is applied, it is the latest,
/// and its checksum is the one this release knows.
pub(crate) fn check_applied(
    version: i64,
    applied: &[(i64, Vec<u8>)],
    known_checksum: &[u8],
) -> Result<(), UndoMigrationError> {
    let latest = applied.iter().map(|(applied, _)| *applied).max();
    let Some((_, checksum)) = applied.iter().find(|(applied, _)| *applied == version) else {
        return Err(UndoMigrationError::NotApplied { version });
    };
    if let Some(latest) = latest
        && latest != version
    {
        return Err(UndoMigrationError::NotTheLatest { version, latest });
    }
    if checksum.as_slice() != known_checksum {
        return Err(UndoMigrationError::Unknown { version });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_migration_that_is_not_the_latest_is_not_undone() {
        let applied = [(20, vec![1]), (21, vec![2]), (22, vec![3])];
        assert_eq!(
            check_applied(21, &applied, &[2]),
            Err(UndoMigrationError::NotTheLatest {
                version: 21,
                latest: 22
            })
        );
    }

    #[test]
    fn the_latest_with_its_known_checksum_is_undone() {
        let applied = [(20, vec![1]), (21, vec![2])];
        assert_eq!(check_applied(21, &applied, &[2]), Ok(()));
        assert_eq!(
            check_applied(21, &applied, &[9]),
            Err(UndoMigrationError::Unknown { version: 21 })
        );
        assert_eq!(
            check_applied(23, &applied, &[2]),
            Err(UndoMigrationError::NotApplied { version: 23 })
        );
    }

    #[test]
    fn only_a_migration_with_a_script_has_one() {
        let rollbacks = [(21, "DROP TABLE issue_label;")];
        assert_eq!(script(&rollbacks, 21), Some("DROP TABLE issue_label;"));
        assert_eq!(script(&rollbacks, 20), None);
    }
}
