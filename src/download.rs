use reqwest::header::{ACCEPT_RANGES, CONTENT_LENGTH, RANGE};
use reqwest::Client;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use crate::config::Config;
use crate::error::IdmError;
use crate::state::{ChunkState, DownloadState};
use crate::storage;

#[derive(Debug, Clone)]
pub enum ProgressMessage {
    ChunkStarted { id: usize, total_size: u64 },
    ChunkProgress { id: usize, downloaded: u64 },
    ChunkFinished { id: usize },
}

pub async fn start_download(
    config: &Config,
    ui_tx: mpsc::Sender<ProgressMessage>,
) -> Result<(), IdmError> {
    // 1. Build the HTTP client with a custom User-Agent to prevent basic bot blocking
    let client = Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) IDM_Rust/1.0")
        .build()?;

    // 2. Fetch headers using GET instead of HEAD to bypass strict server firewalls
    let head_res = client.get(config.target_url.clone()).send().await?;
    let headers = head_res.headers();

    // 3. Extract the total file size from the headers
    let total_size = headers
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_else(|| {
            IdmError::InvalidArgument(
                "Server did not provide the file size. (Missing Content-Length header)".to_string(),
            )
        })?;

    // 4. Fallback Mechanism: Check if the server supports partial downloads (Range requests)
    let support_ranges = headers.get(ACCEPT_RANGES).map(|v| v.as_bytes()) == Some(b"bytes");
    let actual_connections = if support_ranges { config.connections } else { 1 };

    // 5. Allocate the full file size on disk upfront to prevent fragmentation (Lock-Free I/O)
    storage::allocate_file(&config.output_path, total_size).await?;

    // 6. State Management: Load previous download state or create a new one
    let mut state = match DownloadState::load(&config.output_path).await? {
        Some(previous_state) => previous_state,
        None => DownloadState::new(total_size, actual_connections),
    };

    // 7. Setup a communication channel between worker threads and the main thread
    let (worker_tx, mut worker_rx) = mpsc::channel::<ProgressMessage>(100);
    let mut join_set = JoinSet::new();

    // 8. Spawn asynchronous worker threads for each chunk
    for chunk in state.chunks.clone() {
        let client_clone = client.clone();
        let url_clone = config.target_url.to_string();
        let path_clone = config.output_path.clone();
        let tx_clone = worker_tx.clone();

        join_set.spawn(async move {
            download_chunk(client_clone, url_clone, path_clone, chunk, tx_clone).await
        });
    }

    // Drop the original sender so the receiver loop can terminate when workers finish
    drop(worker_tx);

    let mut last_save = Instant::now();

    // 9. Listen to the workers and update the UI & state
    while let Some(msg) = worker_rx.recv().await {
        match msg {
            ProgressMessage::ChunkProgress { id, downloaded } => {
                state.chunks[id].current += downloaded;
            },
            _ => {}
        }

        // Forward the message to the UI thread
        let _ = ui_tx.send(msg).await;

        // 10. Save the download state to disk every 2 seconds to support resume capability
        if last_save.elapsed() > Duration::from_secs(2) {
            state.save(&config.output_path).await?;
            last_save = Instant::now();
        }
    }

    // Wait for all workers to complete gracefully
    while let Some(res) = join_set.join_next().await {
        res??;
    }

    // Final save to ensure 100% completion is recorded
    state.save(&config.output_path).await?;

    Ok(())
}

async fn download_chunk(
    client: Client,
    url: String,
    file_path: PathBuf,
    mut chunk: ChunkState,
    tx: mpsc::Sender<ProgressMessage>,
) -> Result<(), IdmError> {
    let total_chunk_size = chunk.end - chunk.start + 1;

    let _ = tx.send(ProgressMessage::ChunkStarted { id: chunk.id, total_size: total_chunk_size }).await;

    // If the chunk is already fully downloaded from a previous session, exit early
    if chunk.current > chunk.end {
        let _ = tx.send(ProgressMessage::ChunkFinished { id: chunk.id }).await;
        return Ok(());
    }

    // Request only the missing byte range from the server
    let range_header = format!("bytes={}-{}", chunk.current, chunk.end);
    let mut response = client
        .get(&url)
        .header(RANGE, range_header)
        .send()
        .await?
        .error_for_status()?;

    // I/O Buffering: Allocate a 2 MB RAM bucket to prevent disk bottlenecks
    let mut buffer = Vec::with_capacity(2 * 1024 * 1024);
    let mut current_disk_offset = chunk.current;

    // Stream the data in small chunks (usually 8 KB)
    while let Some(data) = response.chunk().await? {
        let len = data.len() as u64;

        // Dump the data into the RAM buffer instead of writing directly to disk
        buffer.extend_from_slice(&data);
        chunk.current += len;

        // Notify the UI immediately for smooth progress bars
        let _ = tx.send(ProgressMessage::ChunkProgress { id: chunk.id, downloaded: len }).await;

        // When the bucket reaches 2 MB, flush it to the disk in one heavy operation
        if buffer.len() >= 2 * 1024 * 1024 {
            storage::write_chunk(&file_path, current_disk_offset, &buffer).await?;

            current_disk_offset += buffer.len() as u64;
            buffer.clear(); // Reset the bucket without deallocating memory
        }
    }

    // Flush any remaining data in the buffer after the stream ends
    if !buffer.is_empty() {
        storage::write_chunk(&file_path, current_disk_offset, &buffer).await?;
    }

    let _ = tx.send(ProgressMessage::ChunkFinished { id: chunk.id }).await;

    Ok(())
}
