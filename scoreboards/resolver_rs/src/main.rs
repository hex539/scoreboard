mod app;
mod gpu;

use anyhow::Result;
use clap::Parser;
use resolver_contest::{load_contest, ResolverController};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "scoreboard-resolver", about = "ICPC scoreboard freeze resolver (Skia)")]
struct Args {
    /// Path to a CLICS contest protobuf file (v2026 container, v1 container, or raw v1).
    #[arg(short, long)]
    file: PathBuf,

    /// Comma-separated group IDs or names to display.
    #[arg(short, long)]
    groups: Option<String>,

    /// Hide non-penalty judgements (such as compile errors) from attempt counts.
    #[arg(long)]
    no_compile_errors: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let contest = load_contest(&args.file)?;
    let resolver =
        ResolverController::new(contest, args.groups.as_deref(), !args.no_compile_errors);
    app::run(resolver)
}
