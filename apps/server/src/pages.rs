use crate::{
    AppState, Auth, Result,
    db::{changed, rows},
    now, ok, random_token, validate,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, put},
};
use openotter_protocol::Page;
use rusqlite::{Connection, Row, params};
use serde::Deserialize;
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/pages", get(list).post(create))
        .route("/api/pages/{id}", put(update).delete(remove))
        .route("/api/pages/{id}/share", put(share))
        .route("/api/shared/{key}", get(shared))
}

fn read(row: &Row<'_>) -> rusqlite::Result<Page> {
    Ok(Page {
        id: row.get(0)?,
        title: row.get(1)?,
        content: row.get(2)?,
        share_id: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

fn find(db: &Connection, owner: i64, id: i64) -> Result<Json<Page>> {
    Ok(Json(db.query_row(
        "SELECT id,title,content,share_id,updated_at FROM pages WHERE owner_id=? AND id=?",
        [owner, id],
        read,
    )?))
}

async fn list(auth: Auth, State(state): State<AppState>) -> Result<Json<Vec<Page>>> {
    state
        .db(move |db| {
            rows(
                db,
                "SELECT id,title,content,share_id,updated_at FROM pages
         WHERE owner_id=? ORDER BY updated_at DESC, id DESC",
                [auth.user.id],
                read,
            )
        })
        .await
        .map(Json)
}

#[derive(Deserialize)]
struct Input {
    title: String,
    content: String,
}

impl Input {
    fn validate(&self) -> Result<()> {
        validate(&self.title, "标题", 100)?;
        validate(&self.content, "正文", 100_000)
    }
}

async fn create(
    auth: Auth,
    State(state): State<AppState>,
    Json(input): Json<Input>,
) -> Result<Json<Page>> {
    input.validate()?;
    state
        .db(move |db| {
            db.execute(
                "INSERT INTO pages(owner_id,title,content,updated_at) VALUES(?,?,?,?)",
                params![auth.user.id, input.title.trim(), input.content, now()],
            )?;
            find(db, auth.user.id, db.last_insert_rowid())
        })
        .await
}

async fn update(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Input>,
) -> Result<Json<Page>> {
    input.validate()?;
    state
        .db(move |db| {
            changed(db.execute(
                "UPDATE pages SET title=?, content=?, updated_at=? WHERE owner_id=? AND id=?",
                params![input.title.trim(), input.content, now(), auth.user.id, id],
            )?)?;
            find(db, auth.user.id, id)
        })
        .await
}

async fn remove(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            changed(db.execute(
                "DELETE FROM pages WHERE owner_id=? AND id=?",
                [auth.user.id, id],
            )?)?;
            Ok(ok())
        })
        .await
}

#[derive(Deserialize)]
struct Sharing {
    shared: bool,
}

async fn share(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Sharing>,
) -> Result<Json<Page>> {
    state
        .db(move |db| {
            // A retried enable is idempotent. Re-enabling after revocation rotates the URL.
            changed(db.execute(
                "UPDATE pages SET share_id = CASE WHEN ? THEN COALESCE(share_id, ?) ELSE NULL END
                WHERE owner_id=? AND id=?",
                params![input.shared, random_token(), auth.user.id, id],
            )?)?;
            find(db, auth.user.id, id)
        })
        .await
}

async fn shared(State(state): State<AppState>, Path(key): Path<String>) -> Result<Json<Page>> {
    state
        .db(move |db| {
            Ok(Json(db.query_row(
                "SELECT p.id,p.title,p.content,p.share_id,p.updated_at FROM pages p
            JOIN users u ON u.id=p.owner_id WHERE p.share_id=? AND u.enabled=1",
                [key],
                read,
            )?))
        })
        .await
}
