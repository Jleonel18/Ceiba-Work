//! The backups of the server (E13-4, D68): what
//! [`PostgresStorage::back_up`] writes, compressed. Names, days and which
//! are kept are shared with the desktop (`ceiba_wiring`).

use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Write as _};
use std::path::Path;

use ceiba_storage_sql::postgres::{BackupError, BackupSummary, PostgresStorage};
use ceiba_wiring::BackupWriter;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

use crate::DatabaseUrl;

/// Backs up the database of a URL.
pub struct PostgresBackup(pub DatabaseUrl);

impl BackupWriter for PostgresBackup {
    const EXTENSION: &'static str = ".backup.gz";
    type Taken = BackupSummary;
    type Error = BackupError;

    async fn write(&self, file: &Path) -> Result<BackupSummary, BackupError> {
        let out = OpenOptions::new().write(true).open(file)?;
        let mut out = GzEncoder::new(BufWriter::new(out), Compression::default());
        let taken = PostgresStorage::back_up(self.0.expose(), &mut out).await?;
        let mut out = out.finish()?;
        out.flush()?;
        out.get_ref().sync_all()?;
        Ok(taken)
    }
}

/// Restores the backup of `file` into the empty database of `url`.
pub async fn restore(url: &DatabaseUrl, file: &Path) -> Result<BackupSummary, BackupError> {
    PostgresStorage::restore(url.expose(), || {
        Ok(BufReader::new(GzDecoder::new(BufReader::new(File::open(
            file,
        )?))))
    })
    .await
}
