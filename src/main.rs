use std::{path::PathBuf, process::ExitCode};

use clap::Parser;

#[derive(Parser)]
#[command(
    version,
    about = "Compose reusable text and skill instructions from a YAML recipe"
)]
struct Args {
    /// Recipe file; source and output paths are relative to its directory.
    #[arg(default_value = "decorator.yaml")]
    recipe: PathBuf,
    /// Report missing or stale outputs without writing any files.
    #[arg(long)]
    check: bool,
}

fn main() -> ExitCode {
    let args = Args::parse();
    match decorator_anything::run(&args.recipe, args.check) {
        Ok(changed) => {
            if changed.is_empty() {
                println!("All outputs are up to date");
            } else {
                for path in changed {
                    println!("Generated {}", path.display());
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
