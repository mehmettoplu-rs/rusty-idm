use std::io::SeekFrom;
use std::path::Path;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::fs::OpenOptions;
use fs4::tokio::AsyncFileExt;

use crate::error::IdmError;

// Pre-allocates the entire file on the hard drive before downloading starts.
// This completely eliminates disk fragmentation and allows Lock-Free concurrent writes.
pub async fn allocate_file(path: &Path, total_size: u64) -> Result<(), IdmError> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true) // If the file exists but we are not resuming, wipe it clean
        .open(path)
        .await?;

    // Tell the OS to reserve the exact bytes needed upfront
    file.allocate(total_size).await.map_err(|e| IdmError::AllocationError(e.to_string()))?;

    Ok(())
}

// Writes a specific buffer chunk directly to its exact mathematical coordinate on the disk.
// Since the file is pre-allocated, threads don't need Mutex locks to write simultaneously.
pub async fn write_chunk(path: &Path, offset: u64, data: &[u8]) -> Result<(), IdmError> {
    // Open the file without truncating it (we just need write access)
    let mut file = OpenOptions::new()
        .write(true)
        .open(path)
        .await?;

    // Jump (Seek) to the exact coordinate (offset) provided by the worker thread
    file.seek(SeekFrom::Start(offset)).await?;

    // Dump the entire RAM buffer to the disk in a single I/O operation
    file.write_all(data).await?;

    Ok(())
}
