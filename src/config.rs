use serde::{Deserialize, Serialize};
use directories::ProjectDirs;
use std::fs;

use std::io;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FeedConfig {
    pub name: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Config {
    pub feeds: Vec<FeedConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            feeds: vec![
                FeedConfig {
                    name: "StackOverflow Blog".to_string(),
                    url: "https://stackoverflow.blog/feed/".to_string(),
                },
                FeedConfig {
                    name: "Rust Blog".to_string(),
                    url: "https://blog.rust-lang.org/feed.xml".to_string(),
                }
            ],
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, io::Error> {
        let proj_dirs = ProjectDirs::from("com", "tui_reader", "rss_reader")
            .ok_or(io::Error::new(io::ErrorKind::Other, "Could not determine config directory"))?;
        let config_path = proj_dirs.config_dir().join("feeds.json");

        if !config_path.exists() {
            let config = Config::default();
            config.save()?;
            return Ok(config);
        }

        let content = fs::read_to_string(config_path)?;
        let config = serde_json::from_str(&content)?;
        Ok(config)
    }

    pub fn save(&self) -> Result<(), io::Error> {
        let proj_dirs = ProjectDirs::from("com", "tui_reader", "rss_reader")
            .ok_or(io::Error::new(io::ErrorKind::Other, "Could not determine config directory"))?;
        let config_dir = proj_dirs.config_dir();
        fs::create_dir_all(config_dir)?;
        
        let config_path = config_dir.join("feeds.json");
        let content = serde_json::to_string_pretty(self)?;
        fs::write(config_path, content)?;
        Ok(())
    }
}
