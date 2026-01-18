use std::{path::PathBuf, time::Duration};
use sha2::{Sha256, Digest};
use directories::ProjectDirs;
use tokio::fs;
use filetime::FileTime;

pub struct CacheManager {
    cache_dir: PathBuf,
}

impl CacheManager {
    pub fn new() -> Self {
        let proj_dirs = ProjectDirs::from("com", "tui_reader", "rss_cache").expect("Cache dir error");
        let cache_dir = proj_dirs.cache_dir().to_path_buf();
        std::fs::create_dir_all(&cache_dir).unwrap();
        Self { cache_dir }
    }

    fn get_hash(&self, url: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(url);
        hex::encode(hasher.finalize())
    }

    pub async fn get_image(&self, url: &str) -> Option<image::DynamicImage> {
        let filename = self.get_hash(url);
        let path = self.cache_dir.join(&filename);

        if path.exists() {
            // FIX: Clone the path here so 'path' isn't moved
            let path_for_thread = path.clone();
            let _ = tokio::task::spawn_blocking(move || {
                let _ = filetime::set_file_times(path_for_thread, FileTime::now(), FileTime::now());
            }).await;
            
            // Now 'path' is still available to be borrowed here
            if let Ok(bytes) = fs::read(&path).await {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    return Some(img);
                }
            }
        }

        if let Ok(res) = reqwest::get(url).await {
            if let Ok(bytes) = res.bytes().await {
                let _ = fs::write(&path, &bytes).await;
                if let Ok(img) = image::load_from_memory(&bytes) {
                    return Some(img);
                }
            }
        }
        None
    }

    #[allow(dead_code)]
    pub async fn run_gc(&self) {
        let max_age = Duration::from_secs(60 * 60 * 24 * 7);
        if let Ok(mut entries) = fs::read_dir(&self.cache_dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                if let Ok(meta) = entry.metadata().await {
                    if meta.modified().unwrap().elapsed().unwrap_or(Duration::ZERO) > max_age {
                        let _ = fs::remove_file(entry.path()).await;
                    }
                }
            }
        }
    }
}
