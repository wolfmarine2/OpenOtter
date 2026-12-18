use crate::{
    AppState, Auth, Error, Result, bots,
    db::{changed, rows},
    now, ok, validate,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post, put},
};
use openotter_protocol::{Bot, Chat, Message};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/messages/{id}/forward", post(forward))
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
        reply_to: row.get(5)?,
        forwarded_to: row.get(6)?,
        reaction: row.get(7)?,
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
                "SELECT id,role,author,content,created_at,reply_to,forwarded_to,reaction FROM messages
              WHERE chat_id=? ORDER BY id",
                [id],
                message,
            )
            .map(Json)
        })
        .await
}

fn speakers(db: &Connection, owner: i64, chat: &Chat) -> Result<Vec<(Bot, String)>> {
    chat.bot_ids
        .iter()
        .map(|id| crate::workspace::context(db, owner, *id))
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
    reply_to: Option<i64>,
}

#[derive(Deserialize)]
struct Destination {
    bot_id: i64,
}

async fn forward(
    auth: Auth,
    State(state): State<AppState>,
    Path(source): Path<i64>,
    Json(dest): Json<Destination>,
) -> Result<Json<Value>> {
    let owner = auth.user.id;
    let bot_id = dest.bot_id;
    let (content,name,existing)=state.db(move |db|{
        let bot=bots::find(db,owner,bot_id)?;
        let content:String=db.query_row("SELECT m.content FROM messages m JOIN chats c ON c.id=m.chat_id
            WHERE m.id=? AND c.owner_id=?",[source,owner],|r|r.get(0))?;
        validate(&content,"转发内容",12_000)?;
        let chat_id:Option<i64>=db.query_row("SELECT c.id FROM chats c JOIN chat_bots b ON c.id=b.chat_id
            WHERE c.owner_id=? AND b.bot_id=? AND (SELECT count(*) FROM chat_bots WHERE chat_id=c.id)=1
            ORDER BY c.updated_at DESC,c.id DESC LIMIT 1",[owner,bot_id],|r|r.get(0)).optional()?;
        Ok((content,bot.name,chat_id))
    }).await?;
    let chat_id = match existing {
        Some(id) => id,
        None => {
            save(
                state.clone(),
                owner,
                None,
                Input {
                    title: name,
                    bot_ids: vec![bot_id],
                },
            )
            .await?
            .0
            .id
        }
    };
    let _ = publish(
        auth,
        state,
        chat_id,
        Prompt {
            content,
            reply_to: None,
        },
        Some((source, bot_id)),
    )
    .await?;
    Ok(Json(serde_json::json!({"chat_id":chat_id,"bot_id":bot_id})))
}

async fn send(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(prompt): Json<Prompt>,
) -> Result<Json<Vec<Message>>> {
    publish(auth, state, id, prompt, None).await
}

async fn publish(
    auth: Auth,
    state: AppState,
    id: i64,
    prompt: Prompt,
    forwarded: Option<(i64, i64)>,
) -> Result<Json<Vec<Message>>> {
    let input = prompt.content.trim().to_string();
    validate(&input, "消息", 12_000)?;
    let owner = auth.user.id;
    let (chat, participants, history, quote) = state
        .db(move |db| {
            let chat = find(db, owner, id)?;
            if let Some((_,bot))=forwarded && chat.bot_ids!=[bot] {
                return Err(Error::conflict("目标会话已修改，请重试"));
            }
            let quote=match prompt.reply_to {
                Some(reply)=>db.query_row("SELECT substr(content,1,4000) FROM messages WHERE id=? AND chat_id=?",[reply,id],|r|r.get::<_,String>(0))?,
                None=>String::new()
            };
            let participants = speakers(db, owner, &chat)?;
            let mut history = rows(
                db,
                "SELECT id,role,author,content,created_at,reply_to,forwarded_to,reaction FROM messages
              WHERE chat_id=? ORDER BY id DESC LIMIT 40",
                [id],
                message,
            )?;
            history.reverse();
            Ok((chat, participants, history, quote))
        })
        .await?;
    let targeted = participants
        .iter()
        .any(|(bot, _)| mentioned(&input, &bot.name));
    let mut turn = vec![Message {
        id: 0,
        role: "user".into(),
        author: auth.user.username,
        content: input.clone(),
        created_at: now(),
        reply_to: prompt.reply_to,
        forwarded_to: None,
        reaction: String::new(),
    }];
    for (bot, reference) in participants
        .iter()
        .filter(|(bot, _)| !targeted || mentioned(&input, &bot.name))
    {
        let mut question = if state.model.info.demo {
            String::new()
        } else {
            reference.clone()
        };
        if !quote.is_empty() {
            question.push_str(&format!("引用消息：{quote}\n\n回复："));
        }
        question.push_str(&input);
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
            reply_to: None,
            forwarded_to: None,
            reaction: String::new(),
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
        if let Some((source,bot))=forwarded {
            changed(tx.execute("UPDATE messages SET forwarded_to=? WHERE id=? AND chat_id IN (SELECT id FROM chats WHERE owner_id=?)",[bot,source,owner])?)?;
        }
        for msg in &mut turn {
            tx.execute("INSERT INTO messages(chat_id,role,author,content,created_at,reply_to) VALUES(?,?,?,?,?,?)",
                params![id, msg.role, msg.author, msg.content, msg.created_at,msg.reply_to])?;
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
