use anyhow::{Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};

/// Default schema for unqualified table names.
pub const DEFAULT_SCHEMA: &str = "musicbrainz";

#[derive(Parser)]
#[command(
    name = "mb",
    about = "Query a local MusicBrainz mirror",
    long_about = "Query a local MusicBrainz mirror.\n\n\
                  Reads the connection string from $MUSICBRAINZ_DATABASE_URL, e.g.\n\
                  postgres://musicbrainz:musicbrainz@127.0.0.1:5432/musicbrainz_db"
)]
pub struct Cli {
    /// Postgres connection string (defaults to $MUSICBRAINZ_DATABASE_URL)
    #[arg(
        long,
        global = true,
        env = "MUSICBRAINZ_DATABASE_URL",
        hide_env_values = true
    )]
    database_url: Option<String>,

    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    pub fn database_url(&self) -> Result<&str> {
        match self.database_url.as_deref() {
            Some(url) => Ok(url),
            None => bail!(
                "no connection string: set MUSICBRAINZ_DATABASE_URL or pass --database-url\n\n  \
                 export MUSICBRAINZ_DATABASE_URL=postgres://musicbrainz:musicbrainz@127.0.0.1:5432/musicbrainz_db\n\n\
                 If the port is refused, the mirror is not publishing it. In musicbrainz-docker:\n  \
                 admin/configure add publishing-db-port"
            ),
        }
    }
}

#[derive(Subcommand)]
pub enum Command {
    /// Dump the rows of a table, e.g. `mb list link_type`
    List(ListArgs),
    /// Show which tables exist, e.g. `mb tables _type`
    Tables(TablesArgs),
}

#[derive(Args)]
pub struct ListArgs {
    /// Table name; unqualified names are looked up in the `musicbrainz` schema
    pub table: String,

    /// Only these columns, in this order (comma-separated)
    #[arg(short, long, value_delimiter = ',')]
    pub columns: Vec<String>,

    /// Order by these columns (comma-separated); defaults to the primary key
    #[arg(short, long, value_delimiter = ',')]
    pub order: Vec<String>,

    /// Reverse the ordering
    #[arg(long)]
    pub desc: bool,

    /// Maximum number of rows; 0 for no limit
    #[arg(short, long, default_value_t = 200)]
    pub limit: i64,

    #[arg(short, long, value_enum, default_value_t = Format::Table)]
    pub format: Format,

    /// Do not truncate long values in table output
    #[arg(long)]
    pub wide: bool,
}

#[derive(Args)]
pub struct TablesArgs {
    /// Only tables whose name contains this substring
    pub pattern: Option<String>,

    /// Schema to look in
    #[arg(short, long, default_value = DEFAULT_SCHEMA)]
    pub schema: String,

    #[arg(short, long, value_enum, default_value_t = Format::Table)]
    pub format: Format,

    /// Do not truncate long values in table output
    #[arg(long)]
    pub wide: bool,
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// Aligned columns for reading
    Table,
    /// A single pretty-printed JSON array
    Json,
    /// One JSON object per line, for `jq`
    Jsonl,
    /// Tab-separated with a header row
    Tsv,
}
