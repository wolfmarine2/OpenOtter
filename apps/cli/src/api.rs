use std::time::Duration;

use openotter_protocol::{Session, User};
use reqwest::{
    Url,
    blocking::{Client, RequestBuilder},
    redirect::Policy,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::Result;

pub struct Api {
    client: Client,
    base: String,
    token: String,
    pub user: User,
}

fn api_base(server: &str) -> Result<String> {
    let url = Url::parse(server)?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" || local && url.scheme() == "http") {
        return Err("请使用 HTTPS，只有本机回环地址可用 HTTP".into());
    }
    if !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("服务器地址只应包含协议、主机和可选端口".into());
    }
    Ok(format!("{url}api"))
}

fn send<T: DeserializeOwned>(request: RequestBuilder) -> Result<T> {
    let response = request.send()?;
    let status = response.status();
    if !status.is_success() {
        let body = response.json::<Value>().unwrap_or_default();
        let reason = body["error"].as_str().unwrap_or("请求失败");
        return Err(format!("{status} · {reason}").into());
    }
    Ok(response.json()?)
}

impl Api {
    pub fn login(server: &str, username: &str, password: &str) -> Result<Self> {
        let base = api_base(server)?;
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(900))
            .redirect(Policy::none())
            .build()?;
        let session: Session = send(
            client
                .post(format!("{base}/token"))
                .json(&json!({ "username": username, "password": password })),
        )?;
        Ok(Self {
            client,
            base,
            user: session.user,
            token: session.token.ok_or("服务器未返回会话令牌")?,
        })
    }

    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        send(
            self.client
                .get(format!("{}{path}", self.base))
                .bearer_auth(&self.token),
        )
    }

    pub fn post<T: DeserializeOwned>(&self, path: &str, body: Value) -> Result<T> {
        send(
            self.client
                .post(format!("{}{path}", self.base))
                .bearer_auth(&self.token)
                .json(&body),
        )
    }

    pub fn logout(self) -> Result<()> {
        self.post::<Value>("/logout", json!({}))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_accepts_only_https_or_local_http_origins() {
        for origin in [
            "https://otter.example",
            "http://127.0.0.1:3000",
            "http://[::1]",
        ] {
            assert_eq!(api_base(origin).unwrap(), format!("{origin}/api"));
        }
        for bad in [
            "http://otter.example",
            "https://user@host",
            "https://host/api",
            "https://host/?x",
        ] {
            assert!(api_base(bad).is_err());
        }
    }
}
