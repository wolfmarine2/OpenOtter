use crate::{
    AppState, Auth, Error, Result, bots,
    db::{changed, rows},
    now, ok, validate,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, put},
};
use openotter_protocol::{Bot, Chat, Message};
use rusqlite::{Connection, Row, params};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/chats", get(list).post(create))
        .route("/api/chats/{id}", put(update).delete(remove))
        .route("/api/chats/{id}/messages", get(messages).post(send))
}

fn chat(row: &Row<'_>) -> rusqlite::Result<Chat> {
    Ok(Chat {
        id: row.get(0)?,
        title: row.get(1)?,
        bot_ids: Vec::new(),
        updated_at: row.get(2)?,
    })
}

fn members(db: &Connection, id: i64) -> Result<Vec<i64>> {
    rows(
        db,
        "SELECT bot_id FROM chat_bots WHERE chat_id=? ORDER BY position",
        [id],
        |r| r.get(0),
    )
}

fn find(db: &Connection, owner: i64, id: i64) -> Result<Chat> {
    let mut entry = db.query_row(
        "SELECT id,title,updated_at FROM chats WHERE owner_id=? AND id=?",
        [owner, id],
        chat,
    )?;
    entry.bot_ids = members(db, id)?;
    Ok(entry)
}

async fn list(auth: Auth, State(state): State<AppState>) -> Result<Json<Vec<Chat>>> {
    state
        .db(move |db| {
            let mut chats = rows(
                db,
                "SELECT id,title,updated_at FROM chats WHERE owner_id=?
            ORDER BY updated_at DESC, id DESC",
                [auth.user.id],
                chat,
            )?;
            for item in &mut chats {
                item.bot_ids = members(db, item.id)?;
            }
            Ok(Json(chats))
        })
        .await
}

#[derive(Deserialize)]
struct Input {
    title: String,
    bot_ids: Vec<i64>,
}

async fn create(
    auth: Auth,
    State(state): State<AppState>,
    Json(input): Json<Input>,
) -> Result<Json<Chat>> {
    save(state, auth.user.id, None, input).await
}

async fn update(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Input>,
) -> Result<Json<Chat>> {
    save(state, auth.user.id, Some(id), input).await
}

async fn save(state: AppState, owner: i64, id: Option<i64>, input: Input) -> Result<Json<Chat>> {
    validate(&input.title, "会话名称", 100)?;
    if !(1..=8).contains(&input.bot_ids.len())
        || input.bot_ids.iter().collect::<HashSet<_>>().len() != input.bot_ids.len()
    {
        return Err(Error::bad("请选择 1 至 8 个不同的机器人"));
    }
    state
        .db(move |db| {
            let tx = db.transaction()?;
            let id = match id {
                Some(id) => {
                    changed(tx.execute(
                        "UPDATE chats SET title=?,updated_at=? WHERE owner_id=? AND id=?",
                        params![input.title.trim(), now(), owner, id],
                    )?)?;
                    tx.execute("DELETE FROM chat_bots WHERE chat_id=?", [id])?;
                    id
                }
                None => {
                    tx.execute(
                        "INSERT INTO chats(owner_id,title,updated_at) VALUES(?,?,?)",
                        params![owner, input.title.trim(), now()],
                    )?;
                    tx.last_insert_rowid()
                }
            };
            for (position, bot_id) in input.bot_ids.into_iter().enumerate() {
                bots::find(&tx, owner, bot_id)?;
                tx.execute(
                    "INSERT INTO chat_bots(owner_id,chat_id,bot_id,position) VALUES(?,?,?,?)",
                    params![owner, id, bot_id, position],
                )?;
            }
            let chat = find(&tx, owner, id)?;
            tx.commit()?;
            Ok(Json(chat))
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
                "DELETE FROM chats WHERE owner_id=? AND id=?",
                [auth.user.id, id],
            )?)?;
            Ok(ok())
        })
        .await
}

fn message(row: &Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: row.get(0)?,
        role: row.get(1)?,
        author: row.get(2)?,
        content: row.get(3)?,
        created_at: row.get(4)?,
    })
}

async fn messages(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<Message>>> {
    state
        .db(move |db| {
            find(db, auth.user.id, id)?;
            rows(
                db,
                "SELECT id,role,author,content,created_at FROM messages
              WHERE chat_id=? ORDER BY id",
                [id],
                message,
            )
            .map(Json)
        })
        .await
}

fn speakers(db: &Connection, owner: i64, chat: &Chat) -> Result<Vec<Bot>> {
    chat.bot_ids
        .iter()
        .map(|id| bots::find(db, owner, *id))
        .collect()
}

fn mentioned(text: &str, name: &str) -> bool {
    text.split(['@', '＠']).skip(1).any(|part| {
        part.get(..name.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(name))
            && part[name.len()..]
                .chars()
                .next()
                .is_none_or(|c| c.is_whitespace() || "，。！？、,.!?:：;；@＠".contains(c))
    })
}

#[derive(Deserialize)]
struct Prompt {
    content: String,
}

async fn send(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(prompt): Json<Prompt>,
) -> Result<Json<Vec<Message>>> {
    let input = prompt.content.trim().to_string();
    validate(&input, "消息", 12_000)?;
    let owner = auth.user.id;
    let (chat, participants, history) = state
        .db(move |db| {
            let chat = find(db, owner, id)?;
            let participants = speakers(db, owner, &chat)?;
            let mut history = rows(
                db,
                "SELECT id,role,author,content,created_at FROM messages
              WHERE chat_id=? ORDER BY id DESC LIMIT 40",
                [id],
                message,
            )?;
            history.reverse();
            Ok((chat, participants, history))
        })
        .await?;
    let targeted = participants.iter().any(|bot| mentioned(&input, &bot.name));
    let mut turn = vec![Message {
        id: 0,
        role: "user".into(),
        author: auth.user.username,
        content: input.clone(),
        created_at: now(),
    }];
    for bot in participants
        .iter()
        .filter(|bot| !targeted || mentioned(&input, &bot.name))
    {
        let mut question = input.clone();
        if turn.len() > 1 {
            question.push_str("\n\n本轮其他机器人的回复：");
            for m in turn.iter().skip(1) {
                question.push_str(&format!(
                    "\n[{}] {}",
                    m.author,
                    m.content.chars().take(4000).collect::<String>()
                ));
            }
        }
        let content = state.model.reply(bot, &history, &question).await?;
        turn.push(Message {
            id: 0,
            role: "assistant".into(),
            author: bot.name.clone(),
            content,
            created_at: now(),
        });
    }

    // Publish a complete turn only if no competing conversation or configuration edit
    // invalidated its snapshot while we were waiting for the model.
    let previous = history.last().map(|m| m.id);
    state.db(move |db| {
        let tx = db.transaction()?;
        let latest: Option<i64> = tx.query_row("SELECT MAX(id) FROM messages WHERE chat_id=?", [id], |r| r.get(0))?;
        let enabled: bool = tx.query_row("SELECT enabled FROM users WHERE id=?", [owner], |r| r.get(0))?;
        if !enabled { return Err(Error::unauthorized("账户已停用")); }
        if previous != latest || chat != find(&tx, owner, id)? || participants != speakers(&tx, owner, &chat)? {
            return Err(Error::conflict("会话或机器人已被修改，请刷新后重试"));
        }
        for msg in &mut turn {
            tx.execute("INSERT INTO messages(chat_id,role,author,content,created_at) VALUES(?,?,?,?,?)",
                params![id, msg.role, msg.author, msg.content, msg.created_at])?;
            msg.id = tx.last_insert_rowid();
        }
        tx.execute("UPDATE chats SET updated_at=? WHERE id=?", [now(), id])?;
        tx.commit()?;
        Ok(Json(turn))
    }).await
}

#[cfg(test)]
mod tests {
    use super::mentioned;

    #[test]
    fn mentions_require_a_whole_name() {
        assert!(mentioned("请 @Writer，＠助手 一起回答", "writer"));
        assert!(mentioned("请 @Writer，＠助手 一起回答", "助手"));
        assert!(!mentioned("@writer2 看看", "Writer"));
        assert!(!mentioned("@海", "海獭"));
        assert!(!mentioned("@海獭", "xx"));
    }
}
