//! Manual integrations. Models cannot grant approvals or access vault tokens.
use crate::{
    AppState, Auth, Error, Result,
    db::{changed, rows},
    now, ok, validate,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{delete, get, post},
};
use rand::{RngCore, rngs::OsRng};
use reqwest::{Client, Url};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use rusqlite::{Connection, Row, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, time::Duration};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/integrations", get(config))
        .route("/api/integrations/github", post(github))
        .route("/api/vault", get(secrets).post(add_secret))
        .route("/api/vault/{id}", delete(remove_secret))
        .route("/api/approvals", get(approvals).post(propose))
        .route("/api/approvals/{id}/approve", post(approve))
        .route("/api/approvals/{id}/reject", post(reject))
}

// Clients only see the host and a digest. The full URL may contain credentials.
fn endpoints() -> Vec<(String, Url)> {
    env::var("OPENOTTER_WEBHOOK_URLS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|item| Url::parse(item.trim()).ok())
        .filter(|url| {
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.host_str().is_some()
                && url.fragment().is_none()
        })
        .map(|url| (hex::encode(Sha256::digest(url.as_str().as_bytes())), url))
        .collect()
}

fn destination(id: &str) -> Result<Url> {
    endpoints()
        .into_iter()
        .find_map(|(key, url)| (key == id).then_some(url))
        .ok_or_else(|| Error::bad("接收地址未启用"))
}

async fn config(_: Auth) -> Json<Value> {
    let targets: Vec<_> = endpoints()
        .into_iter()
        .map(|(id, url)| json!({"id": id, "host": url.host_str()}))
        .collect();
    Json(json!({"targets": targets, "vault_ready": key().is_ok()}))
}

fn key() -> Result<LessSafeKey> {
    let bytes = env::var("OPENOTTER_VAULT_KEY").unwrap_or_default();
    let invalid = || Error::bad("保管库未配置有效的加密密钥");
    let raw = hex::decode(bytes.trim()).map_err(|_| invalid())?;
    let key = UnboundKey::new(&AES_256_GCM, &raw).map_err(|_| invalid())?;
    Ok(LessSafeKey::new(key))
}

fn seal(token: String, scope: &str) -> Result<Vec<u8>> {
    let mut bytes = token.into_bytes();
    let mut nonce = [0; 12];
    OsRng.fill_bytes(&mut nonce);
    key()?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(scope.as_bytes()),
            &mut bytes,
        )
        .map_err(|_| Error::internal("无法保存凭据"))?;
    let mut sealed = nonce.to_vec();
    sealed.extend(bytes);
    Ok(sealed)
}

fn unseal(mut bytes: Vec<u8>, scope: &str) -> Result<String> {
    let invalid = || Error::bad("凭据无法解密，请核对保管库配置");
    let (iv, body) = bytes.split_at_mut_checked(12).ok_or_else(invalid)?;
    let nonce = Nonce::try_assume_unique_for_key(iv).map_err(|_| invalid())?;
    let token = key()?
        .open_in_place(nonce, Aad::from(scope.as_bytes()), body)
        .map_err(|_| invalid())?;
    String::from_utf8(token.to_vec()).map_err(|_| invalid())
}

fn secret_metadata(row: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": row.get::<_, i64>(0)?,
        "name": row.get::<_, String>(1)?,
        "target": row.get::<_, String>(2)?,
        "created_at": row.get::<_, i64>(3)?
    }))
}

async fn secrets(auth: Auth, State(state): State<AppState>) -> Result<Json<Vec<Value>>> {
    state
        .db(move |db| {
            rows(
                db,
                "SELECT id,name,target,created_at FROM integration_secrets
                 WHERE owner_id=? ORDER BY id DESC",
                [auth.user.id],
                secret_metadata,
            )
            .map(Json)
        })
        .await
}

#[derive(Deserialize)]
struct Secret {
    name: String,
    target: String,
    token: String,
}

async fn add_secret(
    auth: Auth,
    State(state): State<AppState>,
    Json(data): Json<Secret>,
) -> Result<Json<Value>> {
    let owner = auth.user.id;
    validate(&data.name, "凭据名称", 80)?;
    validate(&data.token, "令牌", 4096)?;
    if !data.token.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Error::bad("令牌需为可见 ASCII 字符"));
    }
    destination(&data.target)?;
    let name = data.name.trim().to_owned();
    let sealed = seal(data.token, &format!("{owner}:{}:{name}", data.target))?;
    state
        .db(move |db| {
            let inserted = db.execute(
                "INSERT INTO integration_secrets(owner_id,name,target,sealed,created_at)
                 VALUES(?,?,?,?,?) ON CONFLICT(owner_id,name) DO NOTHING",
                params![owner, name, data.target, sealed, now()],
            )?;
            if inserted == 0 {
                return Err(Error::conflict("同名凭据已存在"));
            }
            Ok(Json(db.query_row(
                "SELECT id,name,target,created_at FROM integration_secrets WHERE id=?",
                [db.last_insert_rowid()],
                secret_metadata,
            )?))
        })
        .await
}

async fn remove_secret(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            changed(db.execute(
                "DELETE FROM integration_secrets WHERE owner_id=? AND id=?",
                [auth.user.id, id],
            )?)?;
            Ok(ok())
        })
        .await
}

fn approval(row: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": row.get::<_, i64>(0)?,
        "target": row.get::<_, String>(1)?,
        "secret_name": row.get::<_, Option<String>>(2)?,
        "title": row.get::<_, String>(3)?,
        "input": row.get::<_, String>(4)?,
        "status": row.get::<_, String>(5)?,
        "result": row.get::<_, String>(6)?,
        "created_at": row.get::<_, i64>(7)?,
        "updated_at": row.get::<_, i64>(8)?
    }))
}

async fn approvals(auth: Auth, State(state): State<AppState>) -> Result<Json<Vec<Value>>> {
    state
        .db(move |db| {
            rows(
                db,
                "SELECT id,target,secret_name,title,input,status,result,created_at,updated_at
                 FROM approvals WHERE owner_id=? ORDER BY status='pending' DESC,id DESC LIMIT 100",
                [auth.user.id],
                approval,
            )
            .map(Json)
        })
        .await
}

#[derive(Deserialize)]
struct Proposal {
    target: String,
    secret_id: Option<i64>,
    title: String,
    input: String,
}

async fn propose(
    auth: Auth,
    State(state): State<AppState>,
    Json(data): Json<Proposal>,
) -> Result<Json<Value>> {
    let owner = auth.user.id;
    destination(&data.target)?;
    validate(&data.title, "标题", 100)?;
    validate(&data.input, "正文", 12000)?;
    state
        .db(move |db| {
            let name = match data.secret_id {
                Some(id) => Some(db.query_row(
                    "SELECT name FROM integration_secrets WHERE id=? AND owner_id=? AND target=?",
                    params![id, owner, data.target],
                    |r| r.get::<_, String>(0),
                )?),
                None => None,
            };
            let time = now();
            let n: i64 = db.query_row(
                "SELECT count(*) FROM approvals WHERE owner_id=? AND status='pending'",
                [owner],
                |r| r.get(0),
            )?;
            if n >= 100 {
                return Err(Error::limited("请先处理待审批请求"));
            }
            Ok(Json(db.query_row(
                "INSERT INTO approvals(owner_id,target,secret_id,secret_name,title,input,status,
                 created_at,updated_at) VALUES(?,?,?,?,?,?,'pending',?7,?7)
                 RETURNING id,target,secret_name,title,input,status,result,created_at,updated_at",
                params![
                    owner,
                    data.target,
                    data.secret_id,
                    name,
                    data.title,
                    data.input,
                    time
                ],
                approval,
            )?))
        })
        .await
}

async fn reject(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    state
        .db(move |db| {
            changed(db.execute(
                "UPDATE approvals SET status='rejected',updated_at=?
                 WHERE owner_id=? AND id=? AND status='pending'",
                [now(), auth.user.id, id],
            )?)?;
            Ok(ok())
        })
        .await
}

struct Delivery {
    url: Url,
    payload: Value,
    token: Option<String>,
}

// Claim exactly once. Resolve the current allowlist and token before committing.
fn reserve(db: &mut Connection, owner: i64, id: i64) -> Result<Delivery> {
    let tx = db.transaction()?;
    let (target, secret, payload) = tx.query_row(
        "UPDATE approvals SET status='running',updated_at=?
         WHERE owner_id=? AND id=? AND status='pending' RETURNING target,secret_id,title,input",
        [now(), owner, id],
        |r| {
            let title: String = r.get(2)?;
            let text: String = r.get(3)?;
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<i64>>(1)?,
                json!({"title": title, "text": text}),
            ))
        },
    )?;
    let url = destination(&target)?;
    let token = match secret {
        Some(key) => {
            let (name, bytes) = tx.query_row(
                "SELECT name,sealed FROM integration_secrets WHERE owner_id=? AND id=? AND target=?",
                params![owner, key, target],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)),
            )?;
            Some(unseal(bytes, &format!("{owner}:{target}:{name}"))?)
        }
        None => None,
    };
    tx.commit()?;
    Ok(Delivery {
        url,
        payload,
        token,
    })
}

fn client() -> Result<Client> {
    Client::builder()
        .user_agent(concat!("OpenOtter/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| Error::provider("无法初始化 HTTPS 客户端"))
}

async fn approve(
    auth: Auth,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>> {
    let owner = auth.user.id;
    let client = client()?;
    let delivery = state.db(move |db| reserve(db, owner, id)).await?;
    // Continue saving the outcome even if the browser disconnects.
    tokio::spawn(async move {
        let mut req = client.post(delivery.url).json(&delivery.payload);
        if let Some(token) = delivery.token {
            req = req.bearer_auth(token);
        }
        let (status, result) = match req.send().await {
            Ok(r) if r.status().is_success() => ("success", r.status().to_string()),
            Ok(r) => ("failed", r.status().to_string()),
            Err(_) => ("failed", "HTTPS 请求失败".to_owned()),
        };
        state
            .db(move |db| {
                changed(db.execute(
                    "UPDATE approvals SET status=?,result=?,updated_at=?
                     WHERE owner_id=? AND id=? AND status='running'",
                    params![status, result, now(), owner, id],
                )?)?;
                Ok(Json(json!({"status":status,"result":result})))
            })
            .await
    })
    .await?
}

#[derive(Deserialize)]
struct Lookup {
    repository: String,
}

async fn github(_: Auth, Json(data): Json<Lookup>) -> Result<Json<Value>> {
    let valid = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && !matches!(s, "." | "..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    let (owner, repo) = data
        .repository
        .split_once('/')
        .filter(|(owner, repo)| valid(owner) && valid(repo))
        .ok_or_else(|| Error::bad("请输入有效的 owner/repository"))?;
    let invalid = || Error::provider("无法读取 GitHub 公开仓库，请核对仓库名和访问额度");
    let mut response = client()?
        .get(format!("https://api.github.com/repos/{owner}/{repo}"))
        .send()
        .await
        .map_err(|_| invalid())?
        .error_for_status()
        .map_err(|_| invalid())?;
    let mut bytes = vec![];
    while let Some(chunk) = response.chunk().await.map_err(|_| invalid())? {
        if bytes.len() + chunk.len() > 512_000 {
            return Err(invalid());
        }
        bytes.extend_from_slice(&chunk);
    }
    let doc: Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if !doc["full_name"].is_string() {
        return Err(invalid());
    }
    Ok(Json(json!({
        "repository": doc["full_name"],
        "description": doc["description"],
        "stars": doc["stargazers_count"],
        "branch": doc["default_branch"],
        "language": doc["language"],
        "updated": doc["updated_at"]
    })))
}
