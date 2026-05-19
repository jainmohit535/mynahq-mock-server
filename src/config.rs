use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
pub struct MockConfig {
    #[serde(default)]
    pub server: ServerConfig,

    #[serde(default)]
    pub routes: Vec<RouteConfig>,

    #[serde(default)]
    pub scenarios: HashMap<String, ScenarioConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_port")]
    pub port: u16,

    #[serde(default = "default_host")]
    pub host: String,

    #[serde(default)]
    pub cors: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScenarioConfig {
    pub routes: Vec<RouteConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RouteConfig {
    pub method: String,
    pub path: String,

    #[serde(default)]
    pub query: HashMap<String, MatcherValue>,

    #[serde(default)]
    pub headers: HashMap<String, MatcherValue>,

    #[serde(default)]
    pub body: HashMap<String, MatcherValue>,

    pub response: ResponseConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum MatcherValue {
    Required(String),
    Exact(Value),
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResponseConfig {
    #[serde(default = "default_status")]
    pub status: u16,

    #[serde(default)]
    pub headers: HashMap<String, String>,

    #[serde(default)]
    pub body: Value,

    #[serde(default)]
    pub delay: u64,
}

fn default_port() -> u16 {
    3000
}
fn default_host() -> String {
    "127.0.0.1".to_string()
}
fn default_status() -> u16 {
    200
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            port: default_port(),
            host: default_host(),
            cors: false,
        }
    }
}

impl MockConfig {
    pub fn from_file(path: &str) -> Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path))?;
        serde_yaml::from_str(&raw).with_context(|| format!("Failed to parse YAML config: {}", path))
    }

    pub fn resolve_scenario(mut self, scenario: Option<&str>) -> Result<Self> {
        if let Some(name) = scenario {
            let scenario_config = self
                .scenarios
                .get(name)
                .with_context(|| format!("Scenario not found: {}", name))?;
            self.routes = scenario_config.routes.clone();
        }
        Ok(self)
    }
}
