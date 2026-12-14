use crate::{
    AppState, Auth, Error, Result,
    db::{changed, rows},
    now, ok, validate,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, put},
};
use openotter_protocol::Bot;
use rusqlite::{Connection, Row, params};
use serde::Deserialize;
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/bots", get(list).post(create))
        .route("/api/bots/{id}", put(update).delete(remove))
}

fn read(row: &Row<'_>) -> rusqlite::Result<Bot> {
    Ok(Bot {
        id: row.get(0)?,
        name: row.get(1)?,
        instructions: row.get(2)?,
        memory: row.get(3)?,
        created_at: row.get(4)?,
        model: row.get(5)?,
    })
}

pub fn find(db: &Connection, owner: i64, id: i64) -> Result<Bot> {
    Ok(db.query_row(
        "SELECT id,name,instructions,memory,created_at,model FROM bots WHERE owner_id=? AND id=?",
        [owner, id],
        read,
    )?)
}

async fn list(auth: Auth, State(state): State<AppState>) -> Result<Json<Vec<Bot>>> {
    state.db(move |db| rows(db,
        "SELECT id,name,instructions,memory,created_at,model FROM bots WHERE owner_id=? ORDER BY id DESC",
        [auth.user.id], read)).await.map(Json)
}

#[derive(Deserialize)]
struct Input {
    name: String,
    instructions: String,
    #[serde(default)]
    memory: String,
    #[serde(default)]
    model: String,
}

async fn create(
    auth: Auth,
    State(state): State<AppState>,
    Json(input): Json<Input>,
) -> Result<Json<Bot>> {
    save(state, auth.user.id, None, input).await
}

async fn update(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Input>,
) -> Result<Json<Bot>> {
    save(state, auth.user.id, Some(id), input).await
}

async fn save(state: AppState, owner: i64, id: Option<i64>, input: Input) -> Result<Json<Bot>> {
    let Input {
        name,
        instructions,
        memory,
        model,
    } = input;
    let model = model.trim().to_string();
    state.model.check_model(&model)?;
    validate(&name, "名称", 40)?;
    if name.contains(['@', '＠'])
        || name.contains(char::is_whitespace)
        || name.contains(char::is_control)
    {
        return Err(Error::bad("名称不能包含 @、空白或控制字符"));
    }
    validate(&instructions, "指令", 8000)?;
    if memory.contains('\0') || memory.chars().count() > 8000 {
        return Err(Error::bad("记忆不能超过 8000 个字符"));
    }
    state.db(move |db| {
        let tx = db.transaction()?;
        if let Some(id) = id {
            find(&tx, owner, id)?;
        }
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM bots WHERE owner_id=? AND name=? AND id IS NOT ?)",
            params![owner, name, id], |r| r.get::<_,bool>(0),
        )? {
            return Err(Error::conflict("已有同名机器人"));
        }
        let id = match id {
            Some(id) => {
                tx.execute("UPDATE bots SET name=?, instructions=?, memory=?, model=? WHERE owner_id=? AND id=?",
                    params![name, instructions, memory, model, owner, id])?;
                id
            }
            None => {
                tx.execute("INSERT INTO bots(owner_id,name,instructions,memory,created_at,model) VALUES (?,?,?,?,?,?)",
                    params![owner, name, instructions, memory, now(), model])?;
                tx.last_insert_rowid()
            }
        };
        let bot = find(&tx, owner, id)?;
        tx.commit()?;
        Ok(Json(bot))
    }).await
}

async fn remove(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            let owner = auth.user.id;
            if db.query_row(
                "SELECT EXISTS(SELECT 1 FROM chat_bots WHERE owner_id=?1 AND bot_id=?2
             UNION ALL SELECT 1 FROM routines WHERE owner_id=?1 AND bot_id=?2)",
                [owner, id],
                |r| r.get::<_, bool>(0),
            )? {
                return Err(Error::conflict("请先从会话和任务中移除此机器人"));
            }
            changed(db.execute("DELETE FROM bots WHERE owner_id=? AND id=?", [owner, id])?)?;
            Ok(ok())
        })
        .await
}
