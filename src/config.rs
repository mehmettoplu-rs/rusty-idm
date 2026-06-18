use crate::error::IdmError;
use std::path::PathBuf;
use url::Url;

#[derive(Debug, Clone)]
pub struct Config {
    pub target_url: Url,
    pub output_path: PathBuf,
    pub connections: usize,
}

impl Config {
    pub fn build(mut args: impl Iterator<Item = String>) -> Result<Config, IdmError> {
        args.next(); // Skip the executable name

        let url_str = args
            .next()
            .ok_or_else(|| IdmError::MissingArgument("URL".to_string()))?;

        let target_url = Url::parse(&url_str).map_err(|_| IdmError::InvalidUrl)?;
        if target_url.scheme() != "http" && target_url.scheme() != "https" {
            return Err(IdmError::InvalidUrl);
        }

        let mut connections = 8;
        let mut output_path = std::env::current_dir()?;

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-t" | "--threads" => {
                    let conn_str = args
                        .next()
                        .ok_or_else(|| IdmError::MissingArgument(arg.clone()))?;

                    connections = conn_str
                        .parse::<usize>()
                        .map_err(|_| IdmError::InvalidArgument("Thread count must be a number.".to_string()))?;
                    
                    if connections == 0 || connections > 32 {
                        return Err(IdmError::InvalidArgument("Thread count must be between 1 and 32.".to_string()));
                    }
                },

                "-o" | "--output" => {
                    let dir_str = args
                        .next()
                        .ok_or_else(|| IdmError::MissingArgument(arg.clone()))?;
                    output_path = PathBuf::from(dir_str);
                },

                _ => return Err(IdmError::InvalidArgument(format!("Unknown parameter: {}", arg))),
            }
        }
        
        let safe_output_path = Self::resolve_file_path(&target_url, &output_path);
        
        Ok(Config { 
            target_url, 
            output_path: safe_output_path, 
            connections 
        })
    }

    pub fn resolve_file_path(url: &Url, output_dir: &std::path::Path) -> PathBuf {
        let raw_file_name = url
            .path_segments()
            .and_then(|segments| segments.last())
            .filter(|name| !name.is_empty())
            .unwrap_or("downloaded_file.bin");

        let final_path = output_dir.join(raw_file_name);

        // 1. Check if the file already exists
        if !final_path.exists() {
            return final_path;
        }

        // 2. Check if it's an incomplete download (resume condition)
        let state_file_path = PathBuf::from(format!("{}.idm_state", final_path.display()));
        if state_file_path.exists() {
            return final_path;
        }

        // 3. File exists and is complete. Generate a new name to prevent overwriting
        let file_stem = final_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("downloaded_file");

        let extension = final_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        let mut counter = 1;
        loop {
            let new_name = if extension.is_empty() {
                format!("{} ({})", file_stem, counter)
            } else {
                format!("{} ({}).{}", file_stem, counter, extension)
            };
            let candidate_path = output_dir.join(new_name);

            // Ensure the new candidate name is available
            if !candidate_path.exists() {
                return candidate_path;
            }

            // Check if the candidate name itself is an incomplete download
            let candidate_state_path = PathBuf::from(format!("{}.idm_state", candidate_path.display()));
            if candidate_state_path.exists() {
                return candidate_path;
            }
            
            counter += 1;
        }
    }
}
