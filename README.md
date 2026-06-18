# Rusty-IDM (High-Performance Download Manager)

A blazing-fast, multithreaded download manager built entirely in Rust. Designed to bypass system I/O bottlenecks, manage memory states efficiently, and maximize network bandwidth utilization.

## Core Architecture & Features

* **Vicious Concurrency:** Utilizes `tokio` to split massive files and fetch byte ranges concurrently across 8-32 threads.
* **RAM Buffering (I/O Bottleneck Breaker):** Prevents micro-disk writes and Antivirus throttling by buffering 2MB data chunks in RAM before executing massive, lock-free disk writes.
* **Lock-Free Disk Allocation:** Pre-allocates zeroed file spaces using `fs4` to eliminate disk fragmentation and allow simultaneous thread writes without Mutex bottlenecks.
* **Resilience & State Management:** Saves millisecond-precise binary memory states (`.idm_state`) via the `postcard` crate, allowing graceful resumes from sudden power losses or network drops.
* **Smart Fallback Mechanism:** Automatically detects if a server denies `Accept-Ranges` requests and gracefully falls back to a single-threaded stream to avoid 429 DDoS blocks.
* **Smart Collision Resolver:** Analyzes existing files in the output directory, intelligently distinguishing between incomplete downloads (triggering a resume) and completed files (applying auto-incremented naming to prevent overwrites).

## Installation

Ensure you have Rust and Cargo installed on your system.

```bash
git clone https://github.com/yourusername/rusty-idm.git
cd rusty-idm
cargo build --release
```
The executable will be located at `target/release/rusty_idm.exe` (on Windows) or `target/release/rusty-idm` (on Linux/macOS).

## Usage

The application is run via the command line.

**Standard 8-thread download:**
```bash
rusty-idm "https://example.com/massive-file.iso"
```

**Customizing thread count (for strict servers to bypass 429 errors):**
```bash
rusty-idm "https://example.com/book.pdf" -t 1
```

**Specifying a custom output directory:**
```bash
rusty-idm "https://example.com/video.mp4" -o "C:\Downloads"
```

## Built With

* `reqwest` - High-level HTTP Client (with Rustls for built-in TLS certificates)
* `tokio` - Asynchronous Runtime & Actor Model (MPSC Channels)
* `indicatif` - Lock-Free Asynchronous UI & Progress Bars
* `fs4` - File locking and OS-level disk allocation
* `postcard` - #![no_std] focused binary serialization format