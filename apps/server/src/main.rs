//! OpenOtter's HTTP API, embedded Web application and routine worker.
mod account;
mod auth;
mod bots;
mod chats;
mod db;
mod error;
mod integrations;
mod model;
mod pages;
mod routines;
mod workspace;

use std::{
    env,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use auth::Auth;
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{Method, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use error::{Error, Result};
use model::Model;
use openotter_protocol::Info;
use rand::{RngCore, rngs::OsRng};
use rusqlite::Connection;
use rust_embed::RustEmbed;
use serde_json::{Value, json};
use tokio::net::TcpListener;

#[derive(Clone)]
struct AppState {
    connection: Arc<Mutex<Connection>>,
    model: Arc<Model>,
    secure_cookies: bool,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn random_token() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn ok() -> Json<Value> {
    Json(json!({ "ok": true }))
}

fn validate(text: &str, field: &str, max: usize) -> Result<()> {
    if text.trim().is_empty() || text.chars().count() > max || text.contains('\0') {
        return Err(Error::bad(format!("{field}需为 1 至 {max} 个字符")));
    }
    Ok(())
}

#[derive(RustEmbed)]
#[folder = "../web/"]
struct Web;

async fn web(method: Method, uri: Uri) -> Response {
    if !matches!(method, Method::GET | Method::HEAD) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let path = match uri.path().trim_start_matches('/') {
        "" => "index.html",
        path if path.starts_with("share/") => "index.html",
        path => path,
    };
    let Some(file) = Web::get(path) else {
        return Error::not_found("找不到该资源").into_response();
    };
    let mime = match path.rsplit('.').next() {
        Some("webmanifest") => "application/manifest+json".into(),
        Some("js") => "text/javascript".into(),
        _ => mime_guess::from_path(path)
            .first_or_octet_stream()
            .to_string(),
    };
    ([(header::CONTENT_TYPE, mime)], file.data).into_response()
}

async fn policy(req: Request, next: Next) -> Response {
    let api = req.uri().path().starts_with("/api/");
    let write = api && !matches!(*req.method(), Method::GET | Method::HEAD);
    let cross_origin = req
        .headers()
        .get("sec-fetch-site")
        .is_some_and(|v| v != "same-origin" && v != "none");
    let json_required = api && matches!(*req.method(), Method::POST | Method::PUT | Method::PATCH);
    let json_content = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"));
    let mut response = if write && cross_origin {
        Error::forbidden("请在同源页面操作").into_response()
    } else if json_required && !json_content {
        (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Json(json!({"error":"请使用 application/json"})),
        )
            .into_response()
    } else {
        next.run(req).await
    };
    // Axum extraction rejections otherwise produce plain text and may echo input.
    if api
        && response.status().is_client_error()
        && !response
            .headers()
            .get(header::CONTENT_TYPE)
            .is_some_and(|v| v == "application/json")
    {
        let reason = match response.status() {
            StatusCode::METHOD_NOT_ALLOWED => "请求方法不支持",
            StatusCode::PAYLOAD_TOO_LARGE => "请求过大",
            _ => "请检查地址、JSON 格式和字段类型",
        };
        response = (response.status(), Json(json!({"error":reason}))).into_response();
    }
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        if api { "no-store" } else { "no-cache" }.parse().unwrap(),
    );
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    headers.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    headers.insert(header::CONTENT_SECURITY_POLICY, "default-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'".parse().unwrap());
    response
}

async fn info(_: Auth, State(state): State<AppState>) -> Json<Info> {
    Json(state.model.info.clone())
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(async || ok()))
        .route("/api/info", get(info))
        .merge(auth::routes())
        .merge(account::routes())
        .merge(integrations::routes())
        .merge(workspace::routes())
        .merge(bots::routes())
        .merge(chats::routes())
        .merge(pages::routes())
        .merge(routines::routes())
        .fallback(web)
        .layer(middleware::from_fn(policy))
        .with_state(state)
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate()).expect("SIGTERM");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => (),
            _ = terminate.recv() => (),
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(
        env::var_os("OPENOTTER_DB").unwrap_or_else(|| "data/openotter.sqlite3".into()),
    );
    let bind = env::var("OPENOTTER_BIND").unwrap_or_else(|_| "127.0.0.1:3000".to_string());
    let secure_cookies = env::var("OPENOTTER_SECURE_COOKIES")
        .unwrap_or_else(|_| "false".into())
        .parse()?;
    let state = AppState {
        connection: Arc::new(Mutex::new(db::open(&path)?)),
        model: Arc::new(Model::from_env()?),
        secure_cookies,
    };
    let username = env::var("OPENOTTER_ADMIN_USERNAME").unwrap_or_else(|_| "admin".into());
    let password = env::var("OPENOTTER_ADMIN_PASSWORD").unwrap_or_default();
    auth::bootstrap(&state, &username, &password).await?;
    drop(password);
    let listener = TcpListener::bind(&bind).await?;
    if state.model.info.demo {
        eprintln!(
            "未配置模型，演示模式只回显输入。设置 OPENOTTER_BASE_URL 和 OPENOTTER_MODEL 后重启即可连接模型。"
        );
    }
    println!(
        "OpenOtter {} listening on {}",
        env!("CARGO_PKG_VERSION"),
        listener.local_addr()?
    );
    let worker = tokio::spawn(routines::worker(state.clone()));
    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown())
        .await?;
    worker.abort();
    Ok(())
}
