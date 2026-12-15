// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

use std::error::Error;
use std::process::ExitCode;

use aethermail_core::{APP_NAME, App, AppConfig, StartupError, VERSION};
use aethermail_security::{Decision, PolicyEngine, RuntimeMode};
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "aethermail",
    version,
    about = "Secure, AI-assisted email for the terminal. Foundation slice only."
)]
struct Cli {
    /// Deny every capability, including mail and AI.
    #[arg(long, global = true)]
    safe_mode: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Show the current runtime state.
    Status,
    /// Show built-in capability decisions.
    Policy,
    /// Show recent local audit events.
    Audit {
        /// Number of recent events to show.
        #[arg(
            long,
            default_value_t = 20,
            value_parser = clap::value_parser!(u16).range(1..=500)
        )]
        limit: u16,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("aethermail: {error}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let app = start_app(cli.safe_mode)?;

    match cli.command.unwrap_or(Command::Status) {
        Command::Status => print_status(&app),
        Command::Policy => print_policy(app.policy()),
        Command::Audit { limit } => print_audit(&app, usize::from(limit))?,
    }

    Ok(())
}

fn start_app(safe_mode: bool) -> Result<App, StartupError> {
    App::start(AppConfig {
        safe_mode,
        data_dir: None,
    })
}

fn print_status(app: &App) {
    println!("{APP_NAME} {VERSION}");

    let mode = match app.mode() {
        RuntimeMode::Safe => "safe mode",
        RuntimeMode::Standard => "standard",
    };
    println!("Mode: {mode}");
    println!("Policy: built-in defaults");

    let mut allowed = Vec::new();
    let mut denied = Vec::new();
    for (capability, decision) in app.policy().iter() {
        match decision {
            Decision::Allow => allowed.push(capability.as_str()),
            Decision::Deny => denied.push(capability.as_str()),
        }
    }

    println!("Allowed capabilities: {}", format_list(&allowed));
    println!("Denied capabilities: {}", format_list(&denied));
    println!("Audit log: {}", app.audit().path().display());
    println!("Secret store: interface only; no native backend yet");
    println!(
        "Status: foundation slice. Mail, AI, PGP, plugins and the TUI are not implemented yet."
    );
}

fn print_policy(policy: &PolicyEngine) {
    println!("Policy mode: {}", policy.mode());
    println!();
    println!("{:<12} {:<8} SCOPE", "CAPABILITY", "DECISION");

    for (capability, decision) in policy.iter() {
        println!(
            "{:<12} {:<8} {}",
            capability.as_str(),
            decision.as_str(),
            capability.description()
        );
    }

    println!();
    println!(
        "Policy decisions describe what future code may do. They do not mean the feature is implemented."
    );
}

fn print_audit(app: &App, limit: usize) -> Result<(), Box<dyn Error>> {
    let events = app.audit().tail(limit)?;

    if events.is_empty() {
        println!("No audit events recorded.");
        return Ok(());
    }

    for event in events {
        println!(
            "{}  {:<12}  {}",
            event.timestamp,
            event.action.as_str(),
            event.detail
        );
    }

    Ok(())
}

fn format_list(items: &[&str]) -> String {
    if items.is_empty() {
        "none".to_owned()
    } else {
        items.join(", ")
    }
}
