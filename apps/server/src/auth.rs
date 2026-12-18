//! Browser sessions, native client sessions and instance-wide account management.

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json, Router,
    extract::{FromRequestParts, Path, State},
    http::{HeaderMap, HeaderValue, header, request::Parts},
    routing::{get, patch, post},
};
use openotter_protocol::{Audit, Session, User};
use rand::rngs::OsRng;
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::{AppState, Error, Result, now, ok, random_token};

const COOKIE: &str = "openotter_session";
const SESSION_SECONDS: i64 = 7 * 24 * 60 * 60;
const ADMIN: &str = "superadmin";
const INVALID_SESSION: &str = "请重新登录";
const INVALID_LOGIN: &str = "用户名或密码错误";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/login", post(login))
        .route("/api/token", post(token))
        .route("/api/logout", post(logout))
        .route("/api/me", get(|auth: Auth| async { Json(auth.user) }))
        .route("/api/password", post(change_password))
        .route("/api/admin/users", get(users).post(create_user))
        .route("/api/admin/users/{id}", patch(update_user))
        .route("/api/admin/audit", get(audit_log))
}

fn valid_username(name: &str) -> bool {
    (3..=48).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn validate_account(username: &str, role: &str) -> Result<()> {
    if !valid_username(username) {
        return Err(Error::bad(
            "用户名须为 3–48 位英文字母、数字、点、下划线或短横线",
        ));
    }
    if !matches!(role, ADMIN | "user") {
        return Err(Error::bad("角色须为 superadmin 或 user"));
    }
    Ok(())
}

// Argon2id is deliberately memory-intensive. Keep hashing off the DB connection
// and Tokio executor, and retain the permit if the client disconnects mid-job.
async fn password_job<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    static SLOTS: Semaphore = Semaphore::const_new(8);
    let permit = SLOTS
        .try_acquire()
        .map_err(|_| Error::limited("账户服务繁忙，请稍后重试"))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await?
}

fn hash(password: &str) -> Result<String> {
    Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|value| value.to_string())
        .map_err(|_| Error::internal("密码处理失败"))
}

async fn new_hash(password: String) -> Result<String> {
    if !(12..=256).contains(&password.chars().count()) || password.trim().is_empty() {
        return Err(Error::bad("密码须为 12–256 个字符且不能全为空白"));
    }
    password_job(move || hash(&password)).await
}

fn has_users(db: &Connection) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM users)", [], |row| row.get(0))?)
}

/// Bootstrapping is never a password reset, including when two processes start at once.
pub async fn bootstrap(state: &AppState, username: &str, password: &str) -> Result<()> {
    if state.db(|db| has_users(db)).await? {
        return Ok(());
    }
    if password.is_empty() {
        return Err(Error::bad(
            "首次启动请设置 OPENOTTER_ADMIN_PASSWORD（12–256 个字符）",
        ));
    }
    validate_account(username, ADMIN)?;
    let username = username.to_owned();
    let encoded = new_hash(password.to_owned()).await?;
    state
        .db(move |db| {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if !has_users(&tx)? {
                add_user(&tx, &username, &encoded, ADMIN)?;
                record(&tx, "系统", "初始化超级管理员", &username)?;
            }
            tx.commit()?;
            Ok(())
        })
        .await
}

fn user_row(row: &Row<'_>) -> rusqlite::Result<User> {
    Ok(User {
        id: row.get(0)?,
        username: row.get(1)?,
        role: row.get(2)?,
        enabled: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn add_user(db: &Connection, username: &str, encoded: &str, role: &str) -> Result<User> {
    db.query_row(
        "INSERT INTO users(username, password_hash, role, created_at) VALUES (?,?,?,?)
         ON CONFLICT(username) DO NOTHING RETURNING id, username, role, enabled, created_at",
        params![username, encoded, role, now()],
        user_row,
    )
    .optional()?
    .ok_or_else(|| Error::conflict("此用户名已被使用"))
}

fn record(db: &Connection, actor: &str, action: &str, target: &str) -> Result<()> {
    db.execute(
        "INSERT INTO audit_log(actor, action, target, created_at) VALUES (?,?,?,?)",
        params![actor, action, target, now()],
    )?;
    Ok(())
}

fn digest(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

fn read_token(headers: &HeaderMap) -> Option<&str> {
    if let Some(value) = headers.get(header::AUTHORIZATION) {
        let (scheme, token) = value.to_str().ok()?.split_once(' ')?;
        return scheme.eq_ignore_ascii_case("bearer").then_some(token);
    }
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .find_map(|cookie| {
            let (name, value) = cookie.trim().split_once('=')?;
            (name == COOKIE).then_some(value)
        })
}

fn cookie(value: &str, secure: bool) -> Result<HeaderMap> {
    let age = if value.is_empty() { 0 } else { SESSION_SECONDS };
    let suffix = if secure { "; Secure" } else { "" };
    let value =
        format!("{COOKIE}={value}; Path=/; Max-Age={age}; HttpOnly; SameSite=Strict{suffix}");
    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&value).map_err(|_| Error::internal("无法设置会话"))?,
    );
    Ok(headers)
}

fn session_user(db: &Connection, token_hash: &str) -> Result<User> {
    db.query_row(
        "SELECT u.id, u.username, u.role, u.enabled, u.created_at
         FROM users u JOIN sessions s ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.expires_at > ? AND u.enabled = 1",
        params![token_hash, now()],
        user_row,
    )
    .optional()?
    .ok_or_else(|| Error::unauthorized(INVALID_SESSION))
}

pub struct Auth {
    pub user: User,
    pub(crate) token_hash: String,
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self> {
        let token_hash = read_token(&parts.headers)
            .map(digest)
            .ok_or_else(|| Error::unauthorized(INVALID_SESSION))?;
        state
            .db(move |db| {
                let user = session_user(db, &token_hash)?;
                db.execute(
                    "UPDATE devices SET last_seen=?1 WHERE last_seen<=?1-60
                     AND session_id=(SELECT id FROM sessions WHERE token_hash=?2)",
                    params![now(), token_hash],
                )?;
                Ok(Self { user, token_hash })
            })
            .await
    }
}

#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
}

/// Reserve a login attempt before password verification so concurrent attempts count.
fn login_attempt(db: &Connection, username: &str, timestamp: i64) -> Result<Option<(i64, String)>> {
    let account = db
        .query_row(
            "UPDATE users SET
                 login_attempts = CASE WHEN login_window <= ?1 - 60 THEN 1 ELSE login_attempts + 1 END,
                 login_window = CASE WHEN login_window <= ?1 - 60 THEN ?1 ELSE login_window END
             WHERE username = ?2 AND enabled = 1
             RETURNING id, password_hash, login_attempts",
            params![timestamp, username],
            |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)?)),
        )
        .optional()?;
    match account {
        Some((_, _, count)) if count > 10 => Err(Error::limited("登录尝试过多，请一分钟后重试")),
        Some((id, encoded, _)) => Ok(Some((id, encoded))),
        None => Ok(None),
    }
}

async fn verify_credentials(
    state: &AppState,
    username: String,
    password: String,
) -> Result<Option<(i64, String)>> {
    if !valid_username(&username) || password.chars().count() > 256 {
        return Ok(None);
    }
    let account = state
        .db(move |db| login_attempt(db, &username, now()))
        .await?;
    password_job(move || {
        if let Some((_, ref encoded)) = account {
            let parsed = PasswordHash::new(encoded).map_err(|_| Error::internal("密码处理失败"))?;
            if Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
            {
                return Ok(account);
            }
        } else {
            // Unknown or disabled accounts incur the same expensive operation.
            hash(&password)?;
        }
        Ok(None)
    })
    .await
}

async fn authenticate(
    state: &AppState,
    credentials: Credentials,
    kind: &'static str,
) -> Result<(User, String)> {
    let (id, encoded) = verify_credentials(state, credentials.username, credentials.password)
        .await?
        .ok_or_else(|| Error::unauthorized(INVALID_LOGIN))?;
    let raw = random_token();
    let token_hash = digest(&raw);
    let user = state
        .db(move |db| {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            // Account changes during verification must not resurrect an old password.
            let user = tx
                .query_row(
                    "UPDATE users SET login_attempts = 0, login_window = 0
                     WHERE id = ? AND password_hash = ? AND enabled = 1
                     RETURNING id, username, role, enabled, created_at",
                    params![id, encoded],
                    user_row,
                )
                .optional()?
                .ok_or_else(|| Error::unauthorized(INVALID_LOGIN))?;
            tx.execute("DELETE FROM sessions WHERE expires_at <= ?", [now()])?;
            tx.execute(
                "DELETE FROM sessions WHERE id IN
                 (SELECT id FROM sessions WHERE user_id = ? ORDER BY id DESC LIMIT -1 OFFSET 19)",
                [id],
            )?;
            tx.execute(
                "INSERT INTO sessions(token_hash, user_id, expires_at) VALUES (?,?,?)",
                params![token_hash, id, now() + SESSION_SECONDS],
            )?;
            tx.execute(
                "INSERT INTO devices(session_id,kind,name,created_at,last_seen)
                 VALUES(?,?,?,?4,?4)",
                params![tx.last_insert_rowid(), kind, "", now()],
            )?;
            tx.commit()?;
            Ok(user)
        })
        .await?;
    Ok((user, raw))
}

async fn login(
    State(state): State<AppState>,
    Json(body): Json<Credentials>,
) -> Result<(HeaderMap, Json<Session>)> {
    let (user, raw) = authenticate(&state, body, "web").await?;
    Ok((
        cookie(&raw, state.secure_cookies)?,
        Json(Session { user, token: None }),
    ))
}

async fn token(
    State(state): State<AppState>,
    Json(body): Json<Credentials>,
) -> Result<Json<Session>> {
    let (user, raw) = authenticate(&state, body, "client").await?;
    Ok(Json(Session {
        user,
        token: Some(raw),
    }))
}

async fn logout(State(state): State<AppState>, auth: Auth) -> Result<(HeaderMap, Json<Value>)> {
    state
        .db(move |db| {
            db.execute(
                "DELETE FROM sessions WHERE token_hash = ?",
                [auth.token_hash],
            )?;
            Ok(())
        })
        .await?;
    Ok((cookie("", state.secure_cookies)?, ok()))
}

#[derive(Deserialize)]
struct PasswordChange {
    current_password: String,
    password: String,
}

fn replace_password(db: &Connection, id: i64, encoded: &str) -> Result<()> {
    db.execute(
        "UPDATE users SET password_hash = ?, login_attempts = 0, login_window = 0 WHERE id = ?",
        params![encoded, id],
    )?;
    Ok(())
}

async fn change_password(
    State(state): State<AppState>,
    auth: Auth,
    Json(body): Json<PasswordChange>,
) -> Result<(HeaderMap, Json<Value>)> {
    let id = auth.user.id;
    verify_credentials(&state, auth.user.username, body.current_password)
        .await?
        .ok_or_else(|| Error::bad("当前密码错误"))?;
    let encoded = new_hash(body.password).await?;
    state
        .db(move |db| {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let actor = session_user(&tx, &auth.token_hash)?;
            replace_password(&tx, id, &encoded)?;
            tx.execute("DELETE FROM sessions WHERE user_id = ?", [id])?;
            record(&tx, &actor.username, "修改密码", &actor.username)?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok((cookie("", state.secure_cookies)?, ok()))
}

fn require_admin(user: &User) -> Result<()> {
    if user.role != ADMIN {
        return Err(Error::forbidden("仅超级管理员可执行此操作"));
    }
    Ok(())
}

impl Auth {
    /// Check the session and role inside the same transaction as the action
    /// (another administrator may have revoked either during password hashing).
    async fn admin_transaction<T: Send + 'static>(
        self,
        state: &AppState,
        action: impl FnOnce(&Connection, &User) -> Result<T> + Send + 'static,
    ) -> Result<Json<T>> {
        state
            .db(move |db| {
                let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
                let actor = session_user(&tx, &self.token_hash)?;
                require_admin(&actor)?;
                let result = action(&tx, &actor)?;
                tx.commit()?;
                Ok(Json(result))
            })
            .await
    }
}

async fn users(State(state): State<AppState>, auth: Auth) -> Result<Json<Vec<User>>> {
    auth.admin_transaction(&state, |db, _| {
        crate::db::rows(
            db,
            "SELECT id, username, role, enabled, created_at FROM users ORDER BY id",
            [],
            user_row,
        )
    })
    .await
}

async fn audit_log(State(state): State<AppState>, auth: Auth) -> Result<Json<Vec<Audit>>> {
    auth.admin_transaction(&state, |db, _| {
        crate::db::rows(
            db,
            "SELECT id, actor, action, target, created_at FROM audit_log
             ORDER BY id DESC LIMIT 200",
            [],
            |row| {
                Ok(Audit {
                    id: row.get(0)?,
                    actor: row.get(1)?,
                    action: row.get(2)?,
                    target: row.get(3)?,
                    created_at: row.get(4)?,
                })
            },
        )
    })
    .await
}

#[derive(Deserialize)]
struct CreateUser {
    username: String,
    password: String,
    role: String,
}

async fn create_user(
    State(state): State<AppState>,
    auth: Auth,
    Json(body): Json<CreateUser>,
) -> Result<Json<User>> {
    require_admin(&auth.user)?;
    validate_account(&body.username, &body.role)?;
    let encoded = new_hash(body.password).await?;
    auth.admin_transaction(&state, move |db, actor| {
        let user = add_user(db, &body.username, &encoded, &body.role)?;
        let action = if body.role == ADMIN {
            "创建超级管理员"
        } else {
            "创建普通用户"
        };
        record(db, &actor.username, action, &body.username)?;
        Ok(user)
    })
    .await
}

#[derive(Deserialize)]
struct UpdateUser {
    role: Option<String>,
    enabled: Option<bool>,
    password: Option<String>,
}

async fn update_user(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<i64>,
    Json(body): Json<UpdateUser>,
) -> Result<Json<User>> {
    require_admin(&auth.user)?;
    if body.password.is_none() && body.role.is_none() && body.enabled.is_none() {
        return Err(Error::bad("请指定要修改的字段"));
    }
    let encoded = match body.password {
        Some(_) if id == auth.user.id => return Err(Error::bad("请通过个人设置修改自己的密码")),
        Some(password) => Some(new_hash(password).await?),
        None => None,
    };
    auth.admin_transaction(&state, move |db, actor| {
        let mut user = db.query_row(
            "SELECT id, username, role, enabled, created_at FROM users WHERE id = ?",
            [id],
            user_row,
        )?;
        let role = body.role.unwrap_or_else(|| user.role.clone());
        let enabled = body.enabled.unwrap_or(user.enabled);
        validate_account(&user.username, &role)?;
        if id == actor.id && (!enabled || role != ADMIN) {
            return Err(Error::forbidden("不能停用自己或移除自己的超级管理员权限"));
        }

        let mut actions = Vec::new();
        if user.role != role {
            actions.push(if role == ADMIN {
                "授予超级管理员权限"
            } else {
                "移除超级管理员权限"
            });
            user.role = role;
        }
        if user.enabled != enabled {
            actions.push(if enabled {
                "启用账户"
            } else {
                "停用账户"
            });
            user.enabled = enabled;
        }
        if let Some(encoded) = encoded {
            replace_password(db, id, &encoded)?;
            actions.push("重置密码");
        }
        if !actions.is_empty() {
            db.execute(
                "UPDATE users SET role = ?, enabled = ? WHERE id = ?",
                params![user.role, user.enabled, id],
            )?;
            db.execute("DELETE FROM sessions WHERE user_id = ?", [id])?;
            record(db, &actor.username, &actions.join("、"), &user.username)?;
        }
        Ok(user)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accounts() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(include_str!("../migrations/001_auth.sql"))
            .unwrap();
        add_user(&db, "Admin", "encoded", ADMIN).unwrap();
        db
    }

    #[test]
    fn login_window_is_per_account_case_insensitive_and_does_not_slide() {
        let db = accounts();
        assert!(add_user(&db, "ADMIN", "other", "user").is_err());
        for _ in 0..10 {
            assert!(login_attempt(&db, "admin", 100).unwrap().is_some());
        }
        assert!(login_attempt(&db, "ADMIN", 159).is_err());
        add_user(&db, "Alice", "other", "user").unwrap();
        assert!(login_attempt(&db, "alice", 159).unwrap().is_some());
        assert!(login_attempt(&db, "Admin", 160).unwrap().is_some());
    }

    #[test]
    fn session_requires_unexpired_token_and_active_account() {
        let db = accounts();
        db.execute(
            "INSERT INTO sessions(token_hash, user_id, expires_at)
             SELECT ?, id, ? FROM users",
            params![digest("session"), now() + SESSION_SECONDS],
        )
        .unwrap();
        assert_eq!(
            session_user(&db, &digest("session")).unwrap().username,
            "Admin"
        );
        db.execute("UPDATE users SET enabled = 0", []).unwrap();
        assert!(session_user(&db, &digest("session")).is_err());
        db.execute("UPDATE users SET enabled = 1", []).unwrap();
        db.execute("UPDATE sessions SET expires_at = ?", [now()])
            .unwrap();
        assert!(session_user(&db, &digest("session")).is_err());
    }

    #[test]
    fn browser_cookie_is_http_only_and_native_credentials_take_precedence() {
        let headers = cookie("value", true).unwrap();
        let value = headers[header::SET_COOKIE].to_str().unwrap();
        assert!(value.contains("HttpOnly; SameSite=Strict; Secure"));
        let mut request = HeaderMap::new();
        request.insert(
            header::COOKIE,
            "other=test; openotter_session=browser".parse().unwrap(),
        );
        assert_eq!(read_token(&request), Some("browser"));
        request.insert(header::AUTHORIZATION, "Bearer native".parse().unwrap());
        assert_eq!(read_token(&request), Some("native"));
        request.insert(header::AUTHORIZATION, "invalid".parse().unwrap());
        assert_eq!(read_token(&request), None);
    }
}
