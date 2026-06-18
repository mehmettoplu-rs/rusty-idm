mod config;
mod download;
mod storage;
mod state;
mod error;
mod ui;

use std::env;
use tokio::sync::mpsc;

use crate::config::Config;

#[tokio::main]
async fn main() {
    let args = env::args();

    // 1. Parse command line arguments and build the configuration
    let config = match Config::build(args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Initialization Error: {}", e);
            std::process::exit(1);
        }
    };

    println!("Target URL: {}", config.target_url);
    println!("Output Path: {}", config.output_path.display());
    println!("Connections: {}\n", config.connections);

    // 2. Setup Actor Model (MPSC Channel) for inter-thread communication
    // The download engine will send progress messages to the UI thread
    let (ui_tx, ui_rx) = mpsc::channel(100);

    // 3. Spawn a dedicated asynchronous task for the Terminal UI
    let ui_task = tokio::spawn(async move {
        ui::run_ui(ui_rx).await;
    });

    // 4. Start the core multithreaded download engine
    if let Err(e) = download::start_download(&config, ui_tx).await {
        eprintln!("\n\nCritical Download Error: {:?}", e);
        std::process::exit(1);
    }

    // 5. Wait for the UI task to finish drawing the final 100% state
    let _ = ui_task.await;

    println!("All chunks downloaded and merged successfully!");
}
