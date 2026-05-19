use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "mynahq")]
#[command(version)]
#[command(about = "Mock REST APIs from YAML with one command", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Start the mock API server from a YAML config file
    Serve {
        /// Path to mock YAML file
        file: String,

        /// Override server port from config
        #[arg(short, long)]
        port: Option<u16>,

        /// Scenario to run from the config
        #[arg(short, long)]
        scenario: Option<String>,

        /// Watch the config file and hot reload routes when it changes
        #[arg(short = 'w', long)]
        watch: bool,
    },

    /// Validate a mock YAML config file
    Validate {
        /// Path to mock YAML file
        file: String,

        /// Scenario to validate
        #[arg(short, long)]
        scenario: Option<String>,
    },

    /// List all routes from a mock YAML config file
    Routes {
        /// Path to mock YAML file
        file: String,

        /// Scenario to inspect
        #[arg(short, long)]
        scenario: Option<String>,
    },

    /// Import an OpenAPI YAML/JSON file and generate a Mynahq config
    Import {
        /// Path to OpenAPI YAML/JSON file
        file: String,

        /// Output Mynahq YAML file
        #[arg(short, long, default_value = "mock.yaml")]
        out: String,

        /// Prefix to add to every generated route, for example /api/v1
        #[arg(long, default_value = "")]
        base_path: String,

        /// Port to write into the generated Mynahq config
        #[arg(long, default_value_t = 3000)]
        port: u16,
    },

    /// Create a starter mock.yaml file
    Init {
        /// Output file name. Defaults to mock.yaml
        file: Option<String>,
    },
}
