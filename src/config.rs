use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone)]
pub struct Config {
    pub server: ServerConfig,
    pub models: Vec<ModelConfig>,
}

#[derive(Deserialize, Clone)]
pub struct ServerConfig {
    pub port: u16,
    pub default_model: String,
}

#[derive(Deserialize, Clone)]
pub struct ModelConfig {
    pub alias: String,
    pub url: String,
}

impl Config {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&text)?;
        Ok(config)
    }

    /// Returns a map of alias → URL for fast lookup.
    pub fn alias_map(&self) -> HashMap<String, String> {
        self.models
            .iter()
            .map(|m| (m.alias.clone(), m.url.clone()))
            .collect()
    }

    /// Resolves an alias to a backend URL, falling back to default_model if unknown.
    pub fn resolve(&self, alias: &str, map: &HashMap<String, String>) -> Option<String> {
        map.get(alias)
            .or_else(|| map.get(&self.server.default_model))
            .cloned()
    }
}
