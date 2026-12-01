//! Kapellmeister core: ingestion (fetch → snapshot → project) and the query engine.

pub mod cli;
pub mod fetch;
pub mod grouping;
pub mod mb;
pub mod project;
pub mod query;
pub mod repl;
pub mod serve;
pub mod snapshot;
