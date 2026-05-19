use anyhow::Result;
use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{HeaderName, HeaderValue, StatusCode},
    response::Response,
    routing::any,
    Router,
};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::Path,
    sync::{Arc, RwLock},
    time::Instant,
};
use tokio::time::{sleep, Duration};
use tower_http::cors::CorsLayer;
use tracing::{info, warn};

use crate::{config::MockConfig, matcher, template, validate::validate_config};

#[derive(Debug, Clone)]
pub struct WatchOptions {
    pub file: String,
    pub scenario: Option<String>,
    pub port_override: Option<u16>,
}

#[derive(Clone)]
struct AppState {
    config: Arc<RwLock<MockConfig>>,
}

pub async fn serve(config: MockConfig, watch_options: Option<WatchOptions>) -> Result<()> {
    let addr: SocketAddr = format!("{}:{}", config.server.host, config.server.port).parse()?;
    let cors = config.server.cors;

    let config_store = Arc::new(RwLock::new(config));

    let state = AppState {
        config: config_store.clone(),
    };

    if let Some(options) = watch_options {
        start_config_watcher(options, config_store.clone())?;
    }

    let mut app = Router::new()
        .fallback(any(handle_request))
        .with_state(state);

    if cors {
        app = app.layer(CorsLayer::permissive());
    }

    info!("Mynahq running at http://{}", addr);
    println!("🚀 Mynahq running at http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

fn start_config_watcher(
    options: WatchOptions,
    config_store: Arc<RwLock<MockConfig>>,
) -> Result<()> {
    let file = options.file.clone();
    let scenario = options.scenario.clone();
    let port_override = options.port_override;

    println!("👀 Watching {} for changes", file);

    std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel();

        let mut watcher = match RecommendedWatcher::new(
            move |result| {
                let _ = tx.send(result);
            },
            notify::Config::default(),
        ) {
            Ok(watcher) => watcher,
            Err(err) => {
                eprintln!("⚠️ Failed to start file watcher: {}", err);
                return;
            }
        };

        if let Err(err) = watcher.watch(Path::new(&file), RecursiveMode::NonRecursive) {
            eprintln!("⚠️ Failed to watch {}: {}", file, err);
            return;
        }

        for result in rx {
            match result {
                Ok(event) => {
                    let should_reload = matches!(
                        event.kind,
                        EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_)
                    );

                    if !should_reload {
                        continue;
                    }

                    // Debounce editor save bursts.
                    std::thread::sleep(std::time::Duration::from_millis(120));

                    match reload_config(&file, scenario.as_deref(), port_override) {
                        Ok(new_config) => match config_store.write() {
                            Ok(mut guard) => {
                                *guard = new_config;
                                println!("🔁 Reloaded config from {}", file);
                            }
                            Err(err) => {
                                eprintln!("⚠️ Failed to update config store: {}", err);
                            }
                        },
                        Err(err) => {
                            eprintln!("⚠️ Reload failed: {:#}", err);
                            eprintln!("   Keeping previous valid config active.");
                        }
                    }
                }
                Err(err) => {
                    eprintln!("⚠️ Watch error: {}", err);
                }
            }
        }
    });

    Ok(())
}

fn reload_config(
    path: &str,
    scenario: Option<&str>,
    port_override: Option<u16>,
) -> Result<MockConfig> {
    let mut config = MockConfig::from_file(path)?;

    if let Some(port) = port_override {
        config.server.port = port;
    }

    config = config.resolve_scenario(scenario)?;
    validate_config(&config)?;

    Ok(config)
}

async fn handle_request(State(state): State<AppState>, req: Request) -> Response {
    let started = Instant::now();

    let (parts, body) = req.into_parts();

    let method = parts.method;
    let path = parts.uri.path().to_string();
    let query = parse_query(parts.uri.query().unwrap_or(""));
    let headers = parts.headers;

    let body_json = match to_bytes(body, 1024 * 1024).await {
        Ok(bytes) if !bytes.is_empty() => serde_json::from_slice::<serde_json::Value>(&bytes).ok(),
        _ => None,
    };

    let config = match state.config.read() {
        Ok(guard) => guard.clone(),
        Err(_) => {
            return response_json(
                StatusCode::INTERNAL_SERVER_ERROR,
                serde_json::json!({
                    "error": "Config store is unavailable"
                }),
                HashMap::new(),
            );
        }
    };

    let Some(result) = matcher::find_match(
        &config.routes,
        &method,
        &path,
        &query,
        &headers,
        body_json.as_ref(),
    ) else {
        warn!("{} {} -> 404", method, path);

        let duration = started.elapsed().as_millis();

        println!("{} {} → 404 (no match, {} ms)", method, path, duration);

        return response_json(
            StatusCode::NOT_FOUND,
            serde_json::json!({
                "error": "No mock route matched"
            }),
            HashMap::new(),
        );
    };

    let response_config = &result.route.response;
    if response_config.delay > 0 {
        sleep(Duration::from_millis(response_config.delay)).await;
    }

    let status = StatusCode::from_u16(response_config.status).unwrap_or(StatusCode::OK);
    let body = template::render_value(
        &response_config.body,
        &result.params,
        &query,
        body_json.as_ref(),
    );
    let elapsed = started.elapsed().as_millis();

    info!(
        "{} {} → {} (matched, {} ms)",
        method, path, response_config.status, elapsed
    );
    println!(
        "{} {} → {} (matched, {} ms)",
        method, path, response_config.status, elapsed
    );

    response_json(status, body, response_config.headers.clone())
}

fn parse_query(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter(|part| !part.is_empty())
        .filter_map(|part| {
            let mut pieces = part.splitn(2, '=');
            Some((
                pieces.next()?.to_string(),
                pieces.next().unwrap_or("").to_string(),
            ))
        })
        .collect()
}

fn response_json(
    status: StatusCode,
    body: serde_json::Value,
    headers: HashMap<String, String>,
) -> Response {
    let mut builder = Response::builder().status(status);

    builder = builder.header("content-type", "application/json");
    for (key, value) in headers {
        if let (Ok(name), Ok(value)) = (HeaderName::try_from(key), HeaderValue::try_from(value)) {
            builder = builder.header(name, value);
        }
    }

    builder.body(Body::from(body.to_string())).unwrap()
}
