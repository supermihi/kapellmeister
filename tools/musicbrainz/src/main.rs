mod cli;
mod db;
mod render;

use anyhow::Result;
use clap::Parser;

use crate::cli::{Cli, Command};

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let client = db::connect(cli.database_url()?).await?;

    let (rows, format, wide) = match &cli.command {
        Command::List(args) => {
            let table = db::resolve_table(&client, &args.table).await?;
            (
                db::list(&client, &table, args).await?,
                args.format,
                args.wide,
            )
        }
        Command::Tables(args) => (db::tables(&client, args).await?, args.format, args.wide),
    };

    match render::render(&rows, format, wide) {
        // `mb list ... | head` closes the pipe early. Rust ignores SIGPIPE, so
        // the write surfaces as an error instead; that is a normal exit here.
        Err(e) if is_broken_pipe(&e) => Ok(()),
        other => other,
    }
}

fn is_broken_pipe(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|e| e.kind() == std::io::ErrorKind::BrokenPipe)
}
