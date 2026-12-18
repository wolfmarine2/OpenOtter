//! The worker owns the session and performs one operation at a time.
//! The UI only receives parsed, non-secret view data.
use openotter_protocol::{Audit, Bot, Chat, Info, Message, Page, Routine, Run, Session, User};
use reqwest::{Method, StatusCode, Url, blocking::Client};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::{net::IpAddr, time::Duration};

#[derive(serde::Deserialize)]
pub struct Space {
    pub name: String,
    pub color: String,
    pub bot_ids: Vec<i64>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Todo {
    #[serde(skip_serializing)]
    pub id: i64,
    pub bot_id: i64,
    pub title: String,
    pub details: String,
    pub done: bool,
}

#[derive(serde::Deserialize)]
pub struct Summary {
    pub id: i64,
    pub preview: String,
    pub unread: bool,
}

#[derive(Default, serde::Deserialize)]
pub struct Board {
    pub spaces: Vec<Space>,
    pub summaries: Vec<Summary>,
    pub todos: Vec<Todo>,
}

#[derive(Default, serde::Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub display_name: String,
    pub email: String,
    pub memory: String,
    pub model: String,
    pub density: String,
}

pub struct Workspace {
    pub board: Board,
    pub settings: Preferences,
    pub server: String,
    pub me: User,
    pub info: Info,
    pub bots: Vec<Bot>,
    pub chats: Vec<Chat>,
    pub routines: Vec<Routine>,
    pub pages: Vec<Page>,
}

#[derive(Clone, Copy)]
pub enum Resource {
    Todo(i64),
    Bot(i64),
    Chat(i64),
    Routine(i64),
    Page(i64),
    User(i64),
}

impl Resource {
    fn path(self) -> (String, bool) {
        let (path, id) = match self {
            Self::Todo(id) => ("todos", id),
            Self::Bot(id) => ("bots", id),
            Self::Chat(id) => ("chats", id),
            Self::Routine(id) => ("routines", id),
            Self::Page(id) => ("pages", id),
            Self::User(id) => ("admin/users", id),
        };
        if id == 0 {
            (path.to_owned(), true)
        } else {
            (format!("{path}/{id}"), false)
        }
    }
}

pub enum Request {
    Login {
        server: String,
        username: String,
        password: String,
    },
    Logout,
    ChangePassword(Value),
    Refresh,
    Save(Resource, Value),
    Delete(Resource),
    Messages(i64),
    Send(i64, String, Option<i64>),
    React(i64, String),
    Forward(i64, i64),
    Settings(Value),
    Runs(i64),
    RunNow(i64),
    Share(i64, bool),
    Users,
    Audit,
}

pub enum Update {
    Synced(Box<Workspace>),
    LoggedOut,
    PasswordChanged,
    Deleted(Resource),
    Todo(Todo),
    Reacted(i64, String),
    Forwarded(i64, i64),
    Settings(Preferences),
    Bot(Bot),
    Chat(Chat),
    Routine(Routine),
    Page(Page),
    User(User),
    History(i64, Vec<Message>),
    Sent(i64, Vec<Message>),
    Runs(i64, Vec<Run>),
    Ran(Run),
    Users(Vec<User>),
    Audit(Vec<Audit>),
}

#[derive(Debug)]
pub struct Error {
    pub signed_out: bool,
    pub message: String,
}

impl Error {
    fn new(s: impl Into<String>) -> Self {
        Self {
            signed_out: false,
            message: s.into(),
        }
    }
}

type Result<T> = std::result::Result<T, Error>;

fn server_url(input: &str) -> Result<String> {
    let url = Url::parse(input.trim()).map_err(|_| Error::new("请输入完整的服务器地址"))?;
    if !url.has_host()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Error::new("请仅填写协议、主机名和端口"));
    }
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
    let local = host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
    if !(url.scheme() == "https" || (url.scheme() == "http" && local)) {
        return Err(Error::new("远程服务器需要使用 HTTPS，本机可使用 HTTP"));
    }
    Ok(url.origin().ascii_serialization())
}

struct Api {
    http: Client,
    server: String,
    token: String,
}

impl Api {
    fn login(server: &str, username: String, password: String) -> Result<(Self, Workspace)> {
        let mut api = Self {
            server: server_url(server)?,
            http: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(25))
                .build()
                .map_err(|_| Error::new("无法初始化网络连接"))?,
            token: String::new(),
        };
        let session: Session = api.call(
            Method::POST,
            "token",
            json!({
                "username": username.trim(), "password": password
            }),
        )?;
        api.token = session
            .token
            .filter(|s| !s.is_empty())
            .ok_or_else(|| Error::new("服务器没有返回客户端令牌"))?;
        let workspace = api.workspace(session.user).inspect_err(|_| {
            let _ = api.execute(Request::Logout);
        })?;
        Ok((api, workspace))
    }

    fn call<T: DeserializeOwned>(&self, method: Method, path: &str, body: Value) -> Result<T> {
        let generation = method == Method::POST;
        let mut request = self
            .http
            .request(method, format!("{}/api/{path}", self.server));
        if generation && path.ends_with("/messages") {
            // A group turn can call up to eight models sequentially.
            request = request.timeout(Duration::from_secs(8 * 90 + 30));
        } else if generation && (path.ends_with("/run") || path.ends_with("/forward")) {
            request = request.timeout(Duration::from_secs(120));
        }
        if !self.token.is_empty() {
            request = request.bearer_auth(&self.token);
        }
        if !body.is_null() {
            request = request.json(&body);
        }
        let response = request.send().map_err(|e| {
            if e.is_timeout() {
                Error::new("服务器响应超时，请先刷新确认结果")
            } else {
                Error::new("无法连接，请检查服务器地址、网络及 HTTPS 证书")
            }
        })?;
        let status = response.status();
        if !status.is_success() {
            let message = response
                .json::<Value>()
                .ok()
                .and_then(|v| v.get("error")?.as_str().map(str::to_string))
                .unwrap_or_else(|| format!("服务器返回 {status}"));
            return Err(Error {
                signed_out: status == StatusCode::UNAUTHORIZED && !self.token.is_empty(),
                message,
            });
        }
        response
            .json()
            .map_err(|_| Error::new("响应格式错误，请核对服务器地址和版本"))
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.call(Method::GET, path, Value::Null)
    }

    fn read(&self, chat_id: i64, history: &[Message]) -> Result<()> {
        if let Some(last) = history.last() {
            self.call::<Value>(
                Method::POST,
                &format!("chats/{chat_id}/read"),
                json!({"last_id":last.id}),
            )?;
        }
        Ok(())
    }

    fn workspace(&self, me: User) -> Result<Workspace> {
        Ok(Workspace {
            server: self.server.clone(),
            board: self.get("workspace")?,
            settings: self.get("settings")?,
            me,
            info: self.get("info")?,
            bots: self.get("bots")?,
            chats: self.get("chats")?,
            routines: self.get("routines")?,
            pages: self.get("pages")?,
        })
    }

    fn execute(&self, request: Request) -> Result<Update> {
        match request {
            Request::Login { .. } => unreachable!("handled before authorization"),
            Request::Logout => {
                self.call::<Value>(Method::POST, "logout", json!({}))
                    .map_err(|_| Error {
                        signed_out: true,
                        message: "本地已退出，未能确认服务器会话撤销".into(),
                    })?;
                Ok(Update::LoggedOut)
            }
            Request::ChangePassword(body) => {
                self.call::<Value>(Method::POST, "password", body)?;
                Ok(Update::PasswordChanged)
            }
            Request::Refresh => Ok(Update::Synced(Box::new(self.workspace(self.get("me")?)?))),
            Request::Save(resource, body) => {
                let (path, create) = resource.path();
                let method = if create {
                    Method::POST
                } else if matches!(resource, Resource::User(_)) {
                    Method::PATCH
                } else {
                    Method::PUT
                };
                Ok(match resource {
                    Resource::Todo(_) => Update::Todo(self.call(method, &path, body)?),
                    Resource::Bot(_) => Update::Bot(self.call(method, &path, body)?),
                    Resource::Chat(_) => Update::Chat(self.call(method, &path, body)?),
                    Resource::Routine(_) => Update::Routine(self.call(method, &path, body)?),
                    Resource::Page(_) => Update::Page(self.call(method, &path, body)?),
                    Resource::User(_) => Update::User(self.call(method, &path, body)?),
                })
            }
            Request::Delete(resource) => {
                self.call::<Value>(Method::DELETE, &resource.path().0, json!({}))?;
                Ok(Update::Deleted(resource))
            }
            Request::Messages(id) => {
                let history: Vec<Message> = self.get(&format!("chats/{id}/messages"))?;
                self.read(id, &history)?;
                Ok(Update::History(id, history))
            }
            Request::Send(id, content, reply_to) => {
                let turn: Vec<Message> = self.call(
                    Method::POST,
                    &format!("chats/{id}/messages"),
                    json!({"content":content,"reply_to":reply_to}),
                )?;
                // A read receipt failure must never make a successful send look retryable.
                let _ = self.read(id, &turn);
                Ok(Update::Sent(id, turn))
            }
            Request::React(id, reaction) => {
                self.call::<Value>(
                    Method::PUT,
                    &format!("messages/{id}/reaction"),
                    json!({"reaction":reaction}),
                )?;
                Ok(Update::Reacted(id, reaction))
            }
            Request::Forward(id, bot_id) => {
                self.call::<Value>(
                    Method::POST,
                    &format!("messages/{id}/forward"),
                    json!({"bot_id":bot_id}),
                )?;
                Ok(Update::Forwarded(id, bot_id))
            }
            Request::Settings(body) => Ok(Update::Settings(self.call(
                Method::PATCH,
                "settings",
                body,
            )?)),
            Request::Runs(id) => Ok(Update::Runs(id, self.get(&format!("routines/{id}/runs"))?)),
            Request::RunNow(id) => Ok(Update::Ran(self.call(
                Method::POST,
                &format!("routines/{id}/run"),
                json!({}),
            )?)),
            Request::Share(id, shared) => Ok(Update::Page(self.call(
                Method::PUT,
                &format!("pages/{id}/share"),
                json!({"shared":shared}),
            )?)),
            Request::Users => Ok(Update::Users(self.get("admin/users")?)),
            Request::Audit => Ok(Update::Audit(self.get("admin/audit")?)),
        }
    }
}

pub fn worker(
    ctx: eframe::egui::Context,
    requests: std::sync::mpsc::Receiver<Request>,
    updates: std::sync::mpsc::Sender<Result<Update>>,
) {
    let mut session = None;
    for request in requests {
        let result = match request {
            Request::Login {
                server,
                username,
                password,
            } => Api::login(&server, username, password).map(|(api, workspace)| {
                session = Some(api);
                Update::Synced(Box::new(workspace))
            }),
            other => session
                .as_ref()
                .ok_or_else(|| Error::new("请先登录"))
                .and_then(|api| api.execute(other)),
        };
        if matches!(
            &result,
            Ok(Update::LoggedOut | Update::PasswordChanged)
                | Err(Error {
                    signed_out: true,
                    ..
                })
        ) {
            session = None;
        }
        if updates.send(result).is_err() {
            break;
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_server_origin() {
        assert_eq!(
            server_url(" https://Test.localhost/ ").unwrap(),
            "https://test.localhost"
        );
        for input in ["http://127.0.0.1:3000", "http://localhost", "http://[::1]"] {
            assert_eq!(server_url(input).unwrap(), input);
        }
    }

    #[test]
    fn rejects_insecure_or_ambiguous_server_addresses() {
        for input in [
            "http://example.org",
            "http://localhost.example.net",
            "file:///tmp",
            "https://name@server",
            "https://server/page",
            "https://server?a=b",
            "https://server/#x",
        ] {
            assert!(server_url(input).is_err(), "{input}");
        }
    }
}
