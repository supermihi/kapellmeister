use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use harness::Instance;

/// Test-instance harness: `cargo harness <command>`.
#[derive(Parser)]
struct Cli {
    /// Instance name (directory under testdata/).
    #[arg(long, short, default_value = "mvp", global = true)]
    instance: String,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Re-fetch the instance's snapshot from the MusicBrainz mirror.
    Fetch {
        #[arg(long, env = "MUSICBRAINZ_DATABASE_URL")]
        database_url: String,
    },
    /// Rebuild the instance's database from its snapshot, from scratch.
    Rebuild {
        /// Database path (default: target/instances/<instance>/km.sqlite).
        #[arg(long)]
        db: Option<PathBuf>,
    },
    /// Run `km` against the instance's database, e.g.
    /// `cargo harness km -- suggest --type performance rachma`.
    Km {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run the TUI (`km-tui`) on the instance's database, with an in-process
    /// server; or against a running `km serve` with `-- --server <url>`.
    Tui {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let instance = Instance::new(&cli.instance);
    match cli.command {
        Command::Fetch { database_url } => {
            let m = instance.fetch(&database_url)?;
            eprintln!(
                "fetched {} owned releases into {} ({:?}, MB replication sequence {:?})",
                m.owned_releases.len(),
                instance.snapshot().dir().display(),
                m.counts,
                m.mb_replication_sequence
            );
        }
        Command::Rebuild { db } => {
            let db = db.unwrap_or_else(|| instance.default_db());
            let s = instance.rebuild(&db)?;
            eprintln!(
                "rebuilt {} from {} owned releases / {} snapshot entities: {} albums, {} performances",
                db.display(),
                s.owned_releases,
                s.snapshot_entities,
                s.albums,
                s.performances
            );
        }
        Command::Km { args } => {
            let db = existing_db(&instance)?;
            let mut argv = vec!["km".to_string(), "--db".to_string(), db.display().to_string()];
            argv.extend(args);
            kapellmeister::cli::run(argv)?;
        }
        Command::Tui { args } => {
            let mut argv = vec!["km-tui".to_string()];
            if !args.iter().any(|a| a == "--server" || a.starts_with("--server=")) {
                argv.extend(["--db".to_string(), existing_db(&instance)?.display().to_string()]);
            }
            argv.extend(args);
            kapellmeister_tui::run(argv)?;
        }
    }
    Ok(())
}

fn existing_db(instance: &Instance) -> Result<PathBuf> {
    let db = instance.default_db();
    if !db.exists() {
        anyhow::bail!("{} missing: run `cargo harness rebuild` first", db.display());
    }
    Ok(db)
}
