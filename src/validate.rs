use crate::config::MockConfig;
use anyhow::{bail, Result};

pub fn validate_config(config: &MockConfig) -> Result<()> {
    if config.routes.is_empty() {
        bail!("No routes defined. Add at least one route.");
    }

    for route in &config.routes {
        if route.method.trim().is_empty() {
            bail!("Route has empty method: {}", route.path);
        }
        let method = route.method.to_uppercase();
        let allowed = ["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD"];
        if !allowed.contains(&method.as_str()) {
            bail!(
                "Unsupported method '{}' for path {}",
                route.method,
                route.path
            );
        }
        if !route.path.starts_with('/') {
            bail!("Route path must start with '/': {}", route.path);
        }
        if route.response.status < 100 || route.response.status > 599 {
            bail!(
                "Invalid response status {} for {} {}",
                route.response.status,
                route.method,
                route.path
            );
        }
    }

    Ok(())
}
