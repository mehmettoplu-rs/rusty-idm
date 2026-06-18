use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::fs;

use crate::error::IdmError;

// Represents the exact progress of a single worker thread
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkState {
    pub id: usize,        // Unique identifier for the chunk
    pub start: u64,       // Starting byte index
    pub end: u64,         // Ending byte index
    pub current: u64,     // The current byte index downloaded so far (The Resume Marker)
}

// Represents the global state of the download session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadState {
    pub file_size: u64,
    pub chunks: Vec<ChunkState>,
}

impl DownloadState {
    // Calculates the exact byte ranges for each worker thread mathematically
    pub fn new(file_size: u64, connections: usize) -> Self {
        let mut chunks = Vec::with_capacity(connections);
        let chunk_size = file_size / connections as u64;
        let remainder = file_size % connections as u64;

        let mut current_start = 0;

        for id in 0..connections {
            let mut current_end = current_start + chunk_size - 1;
            
            // The last chunk absorbs any remaining bytes (remainder)
            if id == connections - 1 {
                current_end += remainder;
            }

            chunks.push(ChunkState {
                id,
                start: current_start,
                end: current_end,
                current: current_start,
            });
            current_start = current_end + 1;
        }
        Self { file_size, chunks }
    }

    // Generates the hidden state file path (e.g., "ubuntu.iso.idm_state")
    pub fn get_state_path(base_path: &Path) -> PathBuf {
        let mut state_path = base_path.to_path_buf().into_os_string();
        state_path.push(".idm_state");
        PathBuf::from(state_path)
    }

    // Saves the current progress to disk using 'postcard' (no JSON overhead, lightning-fast binary serialization)
    pub async fn save(&self, base_path: &Path) -> Result<(), IdmError> {
        let state_path = Self::get_state_path(base_path);

        // Serialize the state directly into machine code (binary format)
        let bytes = postcard::to_allocvec(self)?;

        fs::write(state_path, bytes).await?;
        Ok(())
    }

    // Attempts to load a previous download session to resume gracefully
    pub async fn load(base_path: &Path) -> Result<Option<Self>, IdmError> {
        let state_path = Self::get_state_path(base_path);

        if !state_path.exists() {
            return Ok(None);
        }

        let bytes = fs::read(state_path).await?;
        let state: DownloadState = postcard::from_bytes(&bytes)?;

        Ok(Some(state))
    }
}
