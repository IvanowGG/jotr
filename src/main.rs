use clap::Parser;
use colored::Colorize;
use jotr::cli::{Cli, run};

fn main() {
    if let Err(err) = run(Cli::parse()) {
        eprintln!("{} {err:#}", "error:".red().bold());
        std::process::exit(1);
    }
}
