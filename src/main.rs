mod cli;
mod config;
mod matcher;
mod openapi;
mod server;
mod template;
mod validate;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
use config::MockConfig;
use validate::validate_config;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "mynahq=info,tower_http=warn".into()),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Serve {
            file,
            port,
            scenario,
            watch,
        } => {
            let mut config = MockConfig::from_file(&file)?;

            if let Some(port) = port {
                config.server.port = port;
            }

            config = config.resolve_scenario(scenario.as_deref())?;
            validate_config(&config)?;

            let watch_options = if watch {
                Some(server::WatchOptions {
                    file: file.clone(),
                    scenario: scenario.clone(),
                    port_override: port,
                })
            } else {
                None
            };

            server::serve(config, watch_options).await?;
        }

        Commands::Validate { file, scenario } => {
            let config = MockConfig::from_file(&file)?.resolve_scenario(scenario.as_deref())?;
            validate_config(&config)?;
            println!("✅ Config is valid: {}", file);
        }
        Commands::Routes { file, scenario } => {
            let config = MockConfig::from_file(&file)?.resolve_scenario(scenario.as_deref())?;
            validate_config(&config)?;
            println!("Registered routes:\n");
            for route in config.routes {
                println!(
                    "{:<7} {:<30} -> {}",
                    route.method.to_uppercase(),
                    route.path,
                    route.response.status
                );
            }
        }

        Commands::Import {
            file,
            out,
            base_path,
            port,
        } => {
            let options = openapi::ImportOptions { base_path, port };

            openapi::import_openapi_with_options(&file, &out, options)?;

            println!("✅ Generated mynahq config: {}", out);
            println!("Run: mynahq serve {}", out);
        }

        Commands::Init { file } => {
            let target = file.unwrap_or_else(|| "mock.yaml".to_string());
            if std::path::Path::new(&target).exists() {
                anyhow::bail!("{} already exists. Choose another file name.", target);
            }
            std::fs::write(&target, include_str!("../examples/simple.yaml"))?;
            println!("✅ Created {}", target);
            println!("Run: cargo run -- serve {} --watch", target);
        }
    }

    Ok(())
}
