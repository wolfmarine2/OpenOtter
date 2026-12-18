//! Personal preferences, sign-ins and opt-in organization membership.
use crate::{
    AppState, Auth, Error, Result,
    db::{changed, rows},
    now, ok, validate,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{delete, get, patch, post},
};
use openotter_protocol::Bot;
use rusqlite::{Connection, OptionalExtension, params};
use semver::Version;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES: &str = "https://github.com/wolfmarine2/OpenOtter/releases";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/settings", get(settings).patch(update_settings))
        .route("/api/devices", get(devices))
        .route("/api/devices/{id}", patch(rename_device).delete(revoke))
        .route("/api/organization", get(organizations).post(create_org))
        .route(
            "/api/organization/{id}",
            patch(rename_org).delete(remove_org),
        )
        .route("/api/organization/{id}/members", post(invite))
        .route("/api/organization/{id}/accept", post(accept))
        .route("/api/organization/{id}/members/{user}", delete(leave))
        .route("/api/usage", get(usage))
        .route("/api/updates", get(updates))
}

fn defaults() -> Value {
    json!({
        "display_name": "", "email": "", "theme": "system", "style": "original",
        "icon": 0, "density": "comfortable", "language": "zh-CN", "timezone": "auto",
        "model": "", "memory": "", "voice": "", "rate": 1.0, "auto_read": false,
        "enter_send": true, "markdown": true, "experimental": false, "notifications": false
    })
}

fn preferences(db: &Connection, owner: i64) -> Result<Value> {
    let raw: Option<String> = db
        .query_row(
            "SELECT data FROM preferences WHERE user_id=?",
            [owner],
            |r| r.get(0),
        )
        .optional()?;
    let mut data = defaults();
    if let Some(raw) = raw {
        let saved: serde_json::Map<String, Value> =
            serde_json::from_str(&raw).map_err(|_| Error::internal("无法读取偏好设置"))?;
        for (key, value) in saved {
            data[key] = value;
        }
    }
    Ok(data)
}

/// Apply the same account context to interactive conversations and scheduled jobs.
/// An explicit per-bot model always takes precedence over the user's default.
pub fn personalize(db: &Connection, owner: i64, bot: &mut Bot) -> Result<()> {
    let data = preferences(db, owner)?;
    if bot.model.is_empty() {
        bot.model = data["model"].as_str().unwrap_or_default().to_owned();
    }
    if let Some(memory) = data["memory"].as_str().filter(|s| !s.trim().is_empty()) {
        bot.memory.push_str("\n\n用户的共享记忆：\n");
        bot.memory.push_str(memory);
    }
    Ok(())
}

fn response(mut prefs: Value) -> Json<Value> {
    prefs["version"] = json!(VERSION);
    Json(prefs)
}

async fn settings(auth: Auth, State(state): State<AppState>) -> Result<Json<Value>> {
    state
        .db(move |db| preferences(db, auth.user.id).map(response))
        .await
}

fn valid_zone(zone: &str) -> bool {
    matches!(zone, "auto" | "UTC" | "GMT")
        || (zone.len() <= 80
            && zone.contains('/')
            && zone.split('/').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_-+".contains(&c))
            }))
}

fn valid_field(key: &str, value: &Value) -> bool {
    let text = value.as_str().unwrap_or_default();
    let line = |limit| {
        value.is_string() && text.chars().count() <= limit && !text.contains(char::is_control)
    };
    match key {
        "display_name" => line(80),
        "email" => {
            line(254)
                && (text.is_empty()
                    || (!text.contains(char::is_whitespace)
                        && text.split_once('@').is_some_and(|(name, host)| {
                            !name.is_empty() && !host.is_empty() && !host.contains('@')
                        })))
        }
        "theme" => matches!(text, "system" | "light" | "dark"),
        "style" => matches!(text, "original" | "otter" | "mono"),
        "icon" => matches!(value.as_u64(), Some(0..=11)),
        "density" => matches!(text, "comfortable" | "compact"),
        "language" => matches!(text, "zh-CN" | "en"),
        "timezone" => valid_zone(text),
        "model" | "voice" => line(256),
        "memory" => value.is_string() && text.chars().count() <= 8000 && !text.contains('\0'),
        "rate" => value.as_f64().is_some_and(|v| (0.5..=2.0).contains(&v)),
        "auto_read" | "enter_send" | "markdown" | "experimental" | "notifications" => {
            value.is_boolean()
        }
        _ => false,
    }
}

async fn update_settings(
    auth: Auth,
    State(state): State<AppState>,
    Json(input): Json<Value>,
) -> Result<Json<Value>> {
    let Value::Object(fields) = input else {
        return Err(Error::bad("请提交设置字段"));
    };
    if fields.is_empty() || fields.iter().any(|(k, v)| !valid_field(k, v)) {
        return Err(Error::bad("设置字段或值不正确"));
    }
    if let Some(model) = fields.get("model").and_then(Value::as_str) {
        state.model.check_model(model)?;
    }
    let owner = auth.user.id;
    state
        .db(move |db| {
            let tx = db.transaction()?;
            let mut data = preferences(&tx, owner)?;
            for (key, value) in fields {
                data[key] = value;
            }
            tx.execute(
                "INSERT INTO preferences(user_id,data) VALUES(?,?)
                 ON CONFLICT(user_id) DO UPDATE SET data=excluded.data",
                params![owner, data.to_string()],
            )?;
            tx.commit()?;
            Ok(response(data))
        })
        .await
}

async fn devices(auth: Auth, State(state): State<AppState>) -> Result<Json<Vec<Value>>> {
    state
        .db(move |db| {
            rows(
                db,
                "SELECT d.id,d.kind,d.name,d.created_at,d.last_seen,s.expires_at,s.token_hash=?
                 FROM sessions s JOIN devices d ON s.id=d.session_id
                 WHERE s.user_id=? AND s.expires_at>? ORDER BY 7 DESC,d.last_seen DESC,d.id DESC",
                params![auth.token_hash, auth.user.id, now()],
                |r| {
                    Ok(json!({
                        "id":r.get::<_,i64>(0)?, "kind":r.get::<_,String>(1)?,
                        "name":r.get::<_,String>(2)?, "created_at":r.get::<_,i64>(3)?,
                        "last_seen":r.get::<_,i64>(4)?, "expires_at":r.get::<_,i64>(5)?,
                        "current":r.get::<_,bool>(6)?
                    }))
                },
            )
            .map(Json)
        })
        .await
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

async fn rename_device(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Name>,
) -> Result<Json<Value>> {
    validate(&input.name, "设备名称", 80)?;
    state
        .db(move |db| {
            changed(db.execute(
                "UPDATE devices SET name=? WHERE id=? AND session_id IN
                 (SELECT id FROM sessions WHERE user_id=? AND expires_at>?)",
                params![input.name.trim(), id, auth.user.id, now()],
            )?)?;
            Ok(ok())
        })
        .await
}

async fn revoke(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            changed(db.execute(
                "DELETE FROM sessions WHERE user_id=? AND token_hash<>?
                 AND id=(SELECT session_id FROM devices WHERE id=?)",
                params![auth.user.id, auth.token_hash, id],
            )?)?;
            Ok(ok())
        })
        .await
}

async fn organizations(auth: Auth, State(state): State<AppState>) -> Result<Json<Vec<Value>>> {
    let user = auth.user.id;
    state
        .db(move |db| {
            let orgs = rows(
                db,
                "SELECT o.id,o.name,o.owner_id,m.accepted FROM organizations o
                 JOIN memberships m ON m.organization_id=o.id
                 WHERE m.user_id=? ORDER BY o.id",
                [user],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, bool>(3)?,
                    ))
                },
            )?;
            let mut result = Vec::new();
            for (id, name, owner, accepted) in orgs {
                let members = rows(
                    db,
                    "SELECT u.id,u.username,coalesce(json_extract(p.data,'$.display_name'),''),
                     CASE WHEN u.id=?1 THEN 'owner' WHEN m.accepted THEN 'member'
                          ELSE 'invited' END
                     FROM memberships m JOIN users u ON u.id=m.user_id
                     LEFT JOIN preferences p ON p.user_id=u.id
                     WHERE m.organization_id=?2 AND (?3 OR u.id IN (?1,?4))
                     AND (m.accepted OR ?1=?4 OR u.id=?4)
                     ORDER BY (u.id=?1) DESC,u.username",
                    params![owner, id, accepted, user],
                    |r| {
                        Ok(json!({
                            "id":r.get::<_,i64>(0)?, "username":r.get::<_,String>(1)?,
                            "display_name":r.get::<_,String>(2)?, "role":r.get::<_,String>(3)?
                        }))
                    },
                )?;
                result.push(json!({
                    "id":id, "name":name, "owner_id":owner, "members":members
                }));
            }
            Ok(Json(result))
        })
        .await
}

async fn create_org(
    auth: Auth,
    State(state): State<AppState>,
    Json(input): Json<Name>,
) -> Result<Json<Value>> {
    let owner = auth.user.id;
    validate(&input.name, "组织名称", 80)?;
    state
        .db(move |db| {
            let tx = db.transaction()?;
            if tx.execute(
                "INSERT INTO organizations(owner_id,name) VALUES(?,?) ON CONFLICT DO NOTHING",
                params![owner, input.name.trim()],
            )? == 0
            {
                return Err(Error::conflict("组织名称已存在"));
            }
            let id = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO memberships(organization_id,user_id,accepted) VALUES(?,?,1)",
                [id, owner],
            )?;
            tx.commit()?;
            Ok(Json(json!({"id":id})))
        })
        .await
}

async fn rename_org(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Name>,
) -> Result<Json<Value>> {
    let owner = auth.user.id;
    validate(&input.name, "组织名称", 80)?;
    state
        .db(move |db| {
            require_owner(db, owner, id)?;
            if db.execute(
                "UPDATE OR IGNORE organizations SET name=? WHERE owner_id=? AND id=?",
                params![input.name.trim(), owner, id],
            )? == 0
            {
                return Err(Error::conflict("组织名称已存在"));
            }
            Ok(ok())
        })
        .await
}

async fn remove_org(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            changed(db.execute(
                "DELETE FROM organizations WHERE owner_id=? AND id=?",
                [auth.user.id, id],
            )?)?;
            Ok(ok())
        })
        .await
}

#[derive(Deserialize)]
struct Invite {
    username: String,
}

fn require_owner(db: &Connection, owner: i64, id: i64) -> Result<()> {
    db.query_row(
        "SELECT id FROM organizations WHERE owner_id=? AND id=?",
        [owner, id],
        |_| Ok(()),
    )?;
    Ok(())
}

async fn invite(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Invite>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            let tx = db.transaction()?;
            require_owner(&tx, auth.user.id, id)?;
            let user: i64 = tx.query_row(
                "SELECT id FROM users WHERE username=? AND enabled=1",
                [input.username.trim()],
                |r| r.get(0),
            )?;
            if tx.execute(
                "INSERT INTO memberships(organization_id,user_id) VALUES(?,?)
                 ON CONFLICT DO NOTHING",
                [id, user],
            )? == 0
            {
                return Err(Error::conflict("已邀请该用户或该用户已加入"));
            }
            tx.commit()?;
            Ok(ok())
        })
        .await
}

async fn accept(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            changed(db.execute(
                "UPDATE memberships SET accepted=1
                 WHERE organization_id=? AND user_id=? AND accepted=0",
                [id, auth.user.id],
            )?)?;
            Ok(ok())
        })
        .await
}

async fn leave(
    auth: Auth,
    State(state): State<AppState>,
    Path((id, user)): Path<(i64, i64)>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            changed(db.execute(
                "DELETE FROM memberships WHERE organization_id=?1 AND user_id=?2
                 AND EXISTS(SELECT id FROM organizations WHERE id=?1 AND owner_id<>?2
                            AND (owner_id=?3 OR ?2=?3))",
                [id, user, auth.user.id],
            )?)?;
            Ok(ok())
        })
        .await
}

async fn usage(auth: Auth, State(state): State<AppState>) -> Result<Json<Value>> {
    state
        .db(move |db| {
            let totals = db.query_row(
                "SELECT
                  (SELECT count(*) FROM bots WHERE owner_id=?1),
                  (SELECT count(*) FROM chats WHERE owner_id=?1),
                  (SELECT count(*) FROM pages WHERE owner_id=?1),
                  (SELECT count(*) FROM routines WHERE owner_id=?1),
                  (SELECT count(*) FROM runs r JOIN routines t ON r.routine_id=t.id
                   WHERE t.owner_id=?1),
                  count(*),count(*) FILTER(WHERE m.role='assistant'),
                  coalesce(sum(length(m.content)),0)
                 FROM messages m JOIN chats c ON m.chat_id=c.id WHERE c.owner_id=?1",
                [auth.user.id],
                |r| {
                    Ok(json!({
                        "bots":r.get::<_,i64>(0)?, "chats":r.get::<_,i64>(1)?,
                        "pages":r.get::<_,i64>(2)?, "routines":r.get::<_,i64>(3)?,
                        "runs":r.get::<_,i64>(4)?, "messages":r.get::<_,i64>(5)?,
                        "replies":r.get::<_,i64>(6)?, "characters":r.get::<_,i64>(7)?
                    }))
                },
            )?;
            Ok(Json(totals))
        })
        .await
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
}

// GitHub's /latest omits pre-releases. Only use semver tags and build links locally.
fn newest(releases: &[Release]) -> Option<Version> {
    releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| Version::parse(r.tag_name.strip_prefix('v')?).ok())
        .max()
}

async fn updates(_: Auth) -> Result<Json<Value>> {
    let unavailable = || Error::provider("无法获取版本信息，请稍后重试");
    let response = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("OpenOtter")
        .build()
        .map_err(|_| unavailable())?
        .get("https://api.github.com/repos/wolfmarine2/OpenOtter/releases?per_page=30")
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|_| unavailable())?;
    let releases: Vec<Release> = response.json().await.map_err(|_| unavailable())?;
    let latest = newest(&releases).ok_or_else(unavailable)?;
    let current = Version::parse(VERSION).map_err(|_| Error::internal("无效的构建版本"))?;
    Ok(Json(json!({
        "version":VERSION, "latest":latest.to_string(),
        "available": latest.cmp_precedence(&current).is_gt(),
        "url":format!("{RELEASES}/tag/v{latest}")
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_drafts_and_compares_release_tags_numerically() {
        let list: Vec<Release> = serde_json::from_value(json!([
            {"tag_name":"v0.9.0","draft":false},
            {"tag_name":"v0.10.0-rc.1","draft":false},
            {"tag_name":"v1.0.0","draft":true},
            {"tag_name":"../unsupported","draft":false}
        ]))
        .unwrap();
        assert_eq!(newest(&list).unwrap().to_string(), "0.10.0-rc.1");
    }
}
