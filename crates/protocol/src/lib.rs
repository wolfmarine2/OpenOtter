//! Wire types shared by the OpenOtter server and desktop app.
//! All times are Unix seconds in UTC. Input and output shapes are documented in docs/api.md.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub role: String,
    pub enabled: bool,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub user: User,
    /// Returned only to a native client. Browser sessions use an HttpOnly cookie.
    pub token: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Info {
    pub provider: String,
    pub model: String,
    pub demo: bool,
    #[serde(default)]
    pub models: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bot {
    pub id: i64,
    pub name: String,
    pub instructions: String,
    pub memory: String,
    #[serde(default)]
    pub model: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chat {
    pub id: i64,
    pub title: String,
    pub bot_ids: Vec<i64>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    pub id: i64,
    pub role: String,
    pub author: String,
    pub content: String,
    pub created_at: i64,
    #[serde(default)]
    pub reply_to: Option<i64>,
    #[serde(default)]
    pub forwarded_to: Option<i64>,
    #[serde(default)]
    pub reaction: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Routine {
    pub id: i64,
    pub bot_id: i64,
    pub name: String,
    pub prompt: String,
    pub interval_minutes: i64,
    pub enabled: bool,
    pub next_run: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    pub id: i64,
    pub routine_id: i64,
    pub status: String,
    pub output: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    pub id: i64,
    pub title: String,
    pub content: String,
    pub share_id: Option<String>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Audit {
    pub id: i64,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub created_at: i64,
}
