use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::collections::HashMap;
use tokio::sync::mpsc;

use crate::download::ProgressMessage;

// The UI Actor: Runs entirely on its own dedicated Tokio task.
// It receives asynchronous telemetry data from the download workers via an MPSC channel.
// This decoupled architecture ensures the UI drawing never blocks the high-speed download engine.
pub async fn run_ui(mut rx: mpsc::Receiver<ProgressMessage>) {
    // MultiProgress safely manages multiple concurrent progress bars without terminal flickering
    let multi = MultiProgress::new();

    // Maps each worker thread ID to its respective progress bar
    let mut bars: HashMap<usize, ProgressBar> = HashMap::new();

    // Define a sleek, standard open-source CLI aesthetic
    let style = ProgressStyle::with_template(
        "{msg:>15} {spinner:.green} [{elapsed_precise}] [{wide_bar:.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}, {eta})"
    )
    .expect("Invalid progress bar template!")
    .progress_chars("=>-");

    // Continuously listen for incoming messages until the channel is closed
    while let Some(msg) = rx.recv().await {
        match msg {
            ProgressMessage::ChunkStarted { id, total_size } => {
                let pb = multi.add(ProgressBar::new(total_size));
                pb.set_style(style.clone());
                pb.set_message(format!("Chunk #{}", id + 1));
                
                bars.insert(id, pb);
            },

            ProgressMessage::ChunkProgress { id, downloaded } => {
                // Instantly update the specific chunk's progress bar (Lock-Free update)
                if let Some(pb) = bars.get(&id) {
                    pb.inc(downloaded);
                }
            },

            ProgressMessage::ChunkFinished { id } => {
                // Mark the chunk as complete and freeze its progress bar
                if let Some(pb) = bars.get(&id) {
                    pb.finish_with_message(format!("Chunk #{} Done", id + 1));
                }
            }
        }
    }
    // When the channel is dropped (all workers finished), the loop exits naturally.
}
