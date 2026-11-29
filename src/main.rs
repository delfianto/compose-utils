//! Main entry point for the `compose` utility.
//!
//! This tool provides a systemd-integrated wrapper for managing Docker Compose projects,
//! supporting both root and rootless Docker environments.

use anyhow::Result;
use clap::{Parser, Subcommand};

mod commands;
mod compose;
mod core;
mod display;
mod systemd;

use crate::commands::{config, deps};
use crate::core::{enable_verbose, get_context};

/// Command-line interface for managing Docker Compose services with systemd.
#[derive(Parser)]
#[command(name = "compose")]
#[command(about = "Utilities for managing Docker Compose services with Systemd", long_about = None)]
struct Cli {
    /// Enable verbose/debug output.
    #[arg(short, long, global = true)]
    verbose: bool,

    /// The subcommand to execute.
    #[command(subcommand)]
    command: Commands,
}

/// Available subcommands for the application.
#[derive(Subcommand)]
enum Commands {
    /// Manage Systemd services (wraps systemctl).
    #[command(subcommand)]
    Systemd(SystemdCommands),

    /// Execute docker compose up (Internal use by systemd units).
    #[command(visible_alias = "up")]
    Up {
        /// Service name.
        service: Option<String>,
    },
    /// Execute docker compose down (Internal use by systemd units).
    #[command(visible_alias = "down")]
    Down {
        /// Service name.
        service: Option<String>,
    },

    /// Pull new images and restart services if updated.
    Update {
        /// List of service names to update.
        services: Vec<String>,
    },
    /// Pull images for services without restarting.
    Pull {
        /// List of service names to pull images for.
        services: Vec<String>,
    },
    /// List Docker containers and their statuses.
    Ps {
        /// List of service names to filter by (optional).
        services: Vec<String>,
    },
    /// Show resource usage statistics for containers.
    Stats {
        /// List of service names to filter by (optional).
        services: Vec<String>,
    },
    /// Manage service dependencies.
    Deps(deps::DepsArgs),
    /// View or update global configuration.
    Config(config::ConfigArgs),
}

#[derive(Subcommand)]
enum SystemdCommands {
    /// Start services (systemctl start).
    Start {
        /// List of service names to start.
        services: Vec<String>,

        /// Path to dependency configuration file.
        #[arg(long, help = "Path to dependency configuration file")]
        deps: Option<String>,
    },
    /// Stop services (systemctl stop).
    Stop {
        /// List of service names to stop.
        services: Vec<String>,
    },
    /// Restart services (systemctl restart).
    Restart {
        /// List of service names to restart.
        services: Vec<String>,
    },
    /// Show service status (systemctl status).
    Status {
        /// List of service names to check.
        services: Vec<String>,
    },
    /// Enable services to start on boot (systemctl enable).
    Enable {
        /// List of service names to enable.
        services: Vec<String>,

        /// Path to dependency configuration file.
        #[arg(long, help = "Path to dependency configuration file")]
        deps: Option<String>,
    },
    /// Disable services from starting on boot (systemctl disable).
    Disable {
        /// List of service names to disable.
        services: Vec<String>,
    },
    /// View service logs (journalctl).
    Logs {
        /// Service name to view logs for.
        service: String,
        /// Follow log output.
        #[arg(short, long)]
        follow: bool,
        /// Number of lines to show.
        #[arg(short = 'n', long, default_value = "20")]
        lines: usize,
    },
}

/// Entry point of the application.
///
/// Parses command-line arguments, initializes the execution context,
/// and dispatches the command to the appropriate handler.
#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        enable_verbose();
    }

    let ctx = get_context()?;

    match cli.command {
        Commands::Systemd(cmd) => match cmd {
            SystemdCommands::Start { services, deps } => commands::run_start(&ctx, &services, deps).await,
            SystemdCommands::Stop { services } => commands::run_stop(&ctx, &services).await,
            SystemdCommands::Restart { services } => commands::run_restart(&ctx, &services).await,
            SystemdCommands::Status { services } => commands::run_status(&ctx, &services).await,
            SystemdCommands::Enable { services, deps } => commands::run_enable(&ctx, &services, deps).await,
            SystemdCommands::Disable { services } => commands::run_disable(&ctx, &services).await,
            SystemdCommands::Logs { service, follow, lines } => commands::run_logs(&ctx, &service, follow, lines).await,
        },
        
        Commands::Up { service } => commands::internal::run_service(&ctx, service.as_deref()),
        Commands::Down { service } => commands::internal::stop_service(&ctx, service.as_deref()),

        Commands::Update { services } => commands::run_update(&ctx, &services).await,
        Commands::Pull { services } => commands::run_pull(&ctx, &services).await,
        Commands::Ps { services } => commands::ps::run_ps(&ctx, &services).await,
        Commands::Stats { services } => commands::stats::run_stats(&ctx, &services).await,
        Commands::Deps(args) => deps::run(&ctx, args).await,
        Commands::Config(args) => config::run(&ctx, args),
    }
}
