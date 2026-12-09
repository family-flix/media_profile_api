//! Read-only SQL bridge: gives QuickJS sources parameterized `SELECT` access to a
//! local PostgreSQL without exposing a filesystem or arbitrary statements.
//!
//! Defense in depth:
//! 1. `validate_query` accepts only a single `SELECT`/`WITH` statement.
//! 2. The session runs with `default_transaction_read_only = on`.
//! 3. Parameters are bound through the extended protocol (single statement), so
//!    values cannot be spliced into the query text.

use anyhow::{Context, Result, bail, ensure};
use postgres::{Client, NoTls};
use serde_json::Value;
use std::time::Instant;

/// Connection settings for the SQL bridge, usually a local PostgreSQL URL.
pub struct SqlSettings {
    pub url: String,
}

/// Remaining script time in milliseconds, floored at 1 so the session always has
/// a positive `statement_timeout`.
fn remaining_ms(deadline: Instant) -> Result<u128> {
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .context("script timed out")?;
    Ok(remaining.as_millis().max(1))
}

/// Open a connection and pin it to a read-only session bounded by the script
/// deadline. `NoTls` covers local / docker PostgreSQL; TLS-only servers are not
/// supported.
pub fn connect(url: &str, deadline: Instant) -> Result<Client> {
    let mut client = Client::connect(url, NoTls).context("failed to connect to SQL database")?;
    let timeout = remaining_ms(deadline)?;
    client
        .batch_execute(&format!(
            "SET default_transaction_read_only = on; SET statement_timeout = {timeout};"
        ))
        .context("failed to configure SQL session")?;
    Ok(client)
}

/// Reject anything that is not a single read-only `SELECT`/`WITH` statement.
/// Pure function so it can be unit-tested without a database.
pub fn validate_query(query: &str) -> Result<String> {
    let trimmed = query.trim();
    let trimmed = trimmed.strip_suffix(';').unwrap_or(trimmed).trim();
    ensure!(!trimmed.is_empty(), "SQL query is empty");
    ensure!(
        !trimmed.contains(';'),
        "SQL query must be a single statement"
    );
    let lower = trimmed.to_ascii_lowercase();
    ensure!(
        lower.starts_with("select") || lower.starts_with("with"),
        "only read-only SELECT/WITH queries are allowed"
    );
    Ok(trimmed.to_string())
}

fn to_sql(value: &Value) -> Result<Box<dyn postgres::types::ToSql + Sync>> {
    Ok(match value {
        Value::Null => Box::new(None::<i32>),
        Value::Bool(value) => Box::new(*value),
        Value::Number(number) => {
            if let Some(value) = number.as_i64() {
                Box::new(value)
            } else if let Some(value) = number.as_f64() {
                Box::new(value)
            } else {
                bail!("unsupported SQL numeric parameter");
            }
        }
        Value::String(value) => Box::new(value.clone()),
        _ => bail!("unsupported SQL parameter type"),
    })
}

/// Run `sql` with positional `$1..` parameters parsed from `params_json` (a JSON
/// array) and return the rows as a JSON array.
///
/// Each row is wrapped in `to_jsonb(...)::text` so the bridge is type-agnostic:
/// the caller gets exactly the column values the query selects.
pub fn query(
    client: &mut Client,
    sql: &str,
    params_json: &str,
    deadline: Instant,
) -> Result<Value> {
    let sql = validate_query(sql)?;
    let params: Vec<Value> =
        serde_json::from_str(params_json).context("SQL parameters must be a JSON array")?;
    let owned: Vec<Box<dyn postgres::types::ToSql + Sync>> =
        params.iter().map(to_sql).collect::<Result<_>>()?;
    let refs: Vec<&(dyn postgres::types::ToSql + Sync)> = owned.iter().map(|p| &**p).collect();
    let timeout = remaining_ms(deadline)?;
    client
        .batch_execute(&format!("SET statement_timeout = {timeout};"))
        .context("failed to set SQL statement timeout")?;
    let wrapped = format!("SELECT to_jsonb(__r)::text AS __row FROM ({sql}) __r");
    let rows = client.query(&wrapped, &refs).context("SQL query failed")?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let text: String = row.get(0);
        out.push(serde_json::from_str(&text).context("SQL row is not JSON")?);
    }
    Ok(Value::Array(out))
}

#[cfg(test)]
mod tests {
    use super::validate_query;

    #[test]
    fn validate_query_accepts_select_and_with() {
        assert_eq!(validate_query("SELECT 1").unwrap(), "SELECT 1");
        assert_eq!(
            validate_query("  select * from t  ").unwrap(),
            "select * from t"
        );
        assert_eq!(
            validate_query("WITH x AS (SELECT 1) SELECT * FROM x").unwrap(),
            "WITH x AS (SELECT 1) SELECT * FROM x"
        );
        // A single trailing semicolon is stripped.
        assert_eq!(validate_query("SELECT 1;").unwrap(), "SELECT 1");
    }

    #[test]
    fn validate_query_rejects_writes_and_multiple_statements() {
        for sql in [
            "INSERT INTO t VALUES (1)",
            "UPDATE t SET a = 1",
            "DELETE FROM t",
            "DROP TABLE t",
            "",
            "   ",
            "SELECT 1; SELECT 2",
            "SELECT 1; DROP TABLE t",
        ] {
            assert!(validate_query(sql).is_err(), "accepted: {sql:?}");
        }
    }
}
