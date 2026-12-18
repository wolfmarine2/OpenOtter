use crate::{AppState, Error, Result};
use rusqlite::{Connection, Params, Row};
use std::{path::Path, time::Duration};

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_auth.sql"),
    include_str!("../migrations/002_workspace.sql"),
    include_str!("../migrations/003_bot_model.sql"),
    include_str!("../migrations/004_account.sql"),
    include_str!("../migrations/005_integrations.sql"),
    include_str!("../migrations/006_workspace.sql"),
];

pub fn open(path: &Path) -> std::result::Result<Connection, Box<dyn std::error::Error>> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: usize = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > MIGRATIONS.len() {
        return Err("数据库版本过高，无法降级运行".into());
    }
    for sql in &MIGRATIONS[version..] {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", MIGRATIONS.len())?;
    tx.commit()?;
    Ok(db)
}

impl AppState {
    /// Keep SQLite work off the async executor. No lock is held across an await.
    pub async fn db<T, F>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
        T: Send + 'static,
    {
        let conn = self.connection.clone();
        tokio::task::spawn_blocking(move || {
            let mut db = conn.lock().map_err(|_| Error::internal("数据库不可用"))?;
            f(&mut db)
        })
        .await?
    }
}

pub fn rows<T>(
    db: &Connection,
    sql: &str,
    params: impl Params,
    read: fn(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    Ok(db
        .prepare_cached(sql)?
        .query_map(params, read)?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn changed(count: usize) -> Result<()> {
    if count == 0 {
        Err(Error::not_found("找不到该资源"))
    } else {
        Ok(())
    }
}
