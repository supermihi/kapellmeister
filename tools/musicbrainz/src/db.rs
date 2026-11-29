use anyhow::{Context, Result, bail};
use serde_json::Value;
use tokio_postgres::{Client, NoTls};

use crate::cli::{DEFAULT_SCHEMA, ListArgs, TablesArgs};

/// A result set: column names in display order, plus one `Value` per cell.
pub struct Rows {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

pub struct Table {
    /// Schema-qualified and quoted by Postgres itself, safe to interpolate.
    pub ident: String,
    pub columns: Vec<String>,
    pub primary_key: Vec<String>,
}

pub async fn connect(url: &str) -> Result<Client> {
    let (client, connection) = tokio_postgres::connect(url, NoTls)
        .await
        .with_context(|| format!("connecting to {}", redact(url)))?;

    // The connection future drives the socket; it has to keep running for the
    // lifetime of the client.
    tokio::spawn(async move {
        if let Err(e) = connection.await {
            eprintln!("mb: connection error: {e}");
        }
    });

    Ok(client)
}

/// Hide the password when a connection string ends up in an error message.
fn redact(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let Some((userinfo, host)) = rest.split_once('@') else {
        return url.to_string();
    };
    let user = userinfo.split_once(':').map_or(userinfo, |(u, _)| u);
    format!("{scheme}://{user}:***@{host}")
}

pub async fn resolve_table(client: &Client, name: &str) -> Result<Table> {
    // Unqualified names get a second attempt in the MusicBrainz schema, so the
    // tool works whether or not the connection's search_path includes it.
    let mut candidates = vec![name.to_string()];
    if !name.contains('.') {
        candidates.push(format!("{DEFAULT_SCHEMA}.{name}"));
    }

    for candidate in &candidates {
        let row = client
            .query_one(
                "SELECT to_regclass($1::text)::oid, to_regclass($1::text)::text",
                &[candidate],
            )
            .await?;
        let (Some(oid), Some(ident)) = (
            row.get::<_, Option<u32>>(0),
            row.get::<_, Option<String>>(1),
        ) else {
            continue;
        };

        return Ok(Table {
            ident,
            columns: columns_of(client, oid).await?,
            primary_key: primary_key_of(client, oid).await?,
        });
    }

    bail!(
        "no such table: {name}\n\nTry `mb tables` to see what is available, \
         or `mb tables {}` to filter.",
        name.split('.').next_back().unwrap_or(name)
    )
}

async fn columns_of(client: &Client, oid: u32) -> Result<Vec<String>> {
    let rows = client
        .query(
            "SELECT attname FROM pg_attribute
             WHERE attrelid = $1 AND attnum > 0 AND NOT attisdropped
             ORDER BY attnum",
            &[&oid],
        )
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

async fn primary_key_of(client: &Client, oid: u32) -> Result<Vec<String>> {
    let rows = client
        .query(
            "SELECT a.attname
             FROM pg_index i
             CROSS JOIN LATERAL unnest(i.indkey::int2[]) WITH ORDINALITY AS k(attnum, ord)
             JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = k.attnum
             WHERE i.indrelid = $1 AND i.indisprimary
             ORDER BY k.ord",
            &[&oid],
        )
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

pub async fn list(client: &Client, table: &Table, args: &ListArgs) -> Result<Rows> {
    let columns = if args.columns.is_empty() {
        table.columns.clone()
    } else {
        validate(&args.columns, table, "column")?
    };

    let order = if args.order.is_empty() {
        table.primary_key.clone()
    } else {
        validate(&args.order, table, "order column")?
    };

    let select_list = columns
        .iter()
        .map(quote_ident)
        .collect::<Vec<_>>()
        .join(", ");
    let order_clause = if order.is_empty() {
        String::new()
    } else {
        let dir = if args.desc { " DESC" } else { "" };
        let keys = order
            .iter()
            .map(|c| format!("{}{dir}", quote_ident(c)))
            .collect::<Vec<_>>()
            .join(", ");
        format!(" ORDER BY {keys}")
    };
    // `limit` is an i64 parsed by clap, so interpolating it cannot inject SQL.
    let limit_clause = if args.limit > 0 {
        format!(" LIMIT {}", args.limit)
    } else {
        String::new()
    };

    // to_json() hands back one JSON object per row, which sidesteps having to
    // map every Postgres type these tables use into a Rust type.
    let sql = format!(
        "SELECT to_json(t) FROM (SELECT {select_list} FROM {}{order_clause}{limit_clause}) t",
        table.ident
    );

    let rows = client
        .query(&sql, &[])
        .await
        .with_context(|| format!("running: {sql}"))?;

    let rows = rows
        .iter()
        .map(|row| {
            let object: Value = row.get(0);
            columns
                .iter()
                .map(|c| object.get(c).cloned().unwrap_or(Value::Null))
                .collect()
        })
        .collect();

    Ok(Rows { columns, rows })
}

pub async fn tables(client: &Client, args: &TablesArgs) -> Result<Rows> {
    // reltuples is an estimate maintained by ANALYZE, and is -1 for a relation
    // that has never been analyzed.
    let rows = client
        .query(
            "SELECT c.relname::text AS table,
                    CASE c.relkind WHEN 'r' THEN 'table' WHEN 'p' THEN 'partitioned'
                                   WHEN 'v' THEN 'view'  WHEN 'm' THEN 'matview' END AS kind,
                    CASE WHEN c.reltuples < 0 THEN NULL ELSE c.reltuples::bigint END AS est_rows
             FROM pg_class c
             JOIN pg_namespace n ON n.oid = c.relnamespace
             WHERE c.relkind IN ('r', 'p', 'v', 'm')
               AND n.nspname = $1
               AND ($2::text IS NULL OR c.relname LIKE '%' || $2 || '%')
             ORDER BY c.relname",
            &[&args.schema, &args.pattern],
        )
        .await?;

    if rows.is_empty() {
        let known: Vec<String> = client
            .query(
                "SELECT nspname::text FROM pg_namespace
                 WHERE nspname NOT LIKE 'pg\\_%' AND nspname <> 'information_schema'
                 ORDER BY nspname",
                &[],
            )
            .await?
            .iter()
            .map(|r| r.get(0))
            .collect();
        match &args.pattern {
            Some(p) => bail!("no table in schema `{}` matching `{p}`", args.schema),
            None => bail!(
                "schema `{}` has no tables; schemas here: {}",
                args.schema,
                known.join(", ")
            ),
        }
    }

    let rows = rows
        .iter()
        .map(|row| {
            vec![
                Value::from(row.get::<_, String>(0)),
                Value::from(row.get::<_, Option<String>>(1)),
                Value::from(row.get::<_, Option<i64>>(2)),
            ]
        })
        .collect();

    Ok(Rows {
        columns: vec!["table".into(), "kind".into(), "est_rows".into()],
        rows,
    })
}

fn validate(requested: &[String], table: &Table, what: &str) -> Result<Vec<String>> {
    for name in requested {
        if !table.columns.iter().any(|c| c == name) {
            bail!(
                "no such {what} `{name}` on {}\n\navailable: {}",
                table.ident,
                table.columns.join(", ")
            );
        }
    }
    Ok(requested.to_vec())
}

fn quote_ident(name: impl AsRef<str>) -> String {
    format!("\"{}\"", name.as_ref().replace('"', "\"\""))
}
