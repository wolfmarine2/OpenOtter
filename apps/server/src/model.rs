use crate::{Error, Result};
use openotter_protocol::{Bot, Info, Message};
use reqwest::{Client, Url};
use serde_json::{Value, json};
use std::{env, time::Duration};
use tokio::sync::Semaphore;

pub struct Model {
    pub info: Info,
    client: Client,
    endpoint: Option<Url>,
    api_key: String,
    requests: Semaphore,
}

fn setting(name: &str) -> String {
    env::var(name).unwrap_or_default().trim().to_string()
}

fn endpoint(base: &str) -> Result<Url> {
    let invalid = || {
        Error::bad(
            "OPENOTTER_BASE_URL 需使用 HTTPS 或本机 HTTP 地址，且不能包含凭据、查询参数或片段",
        )
    };
    let mut url = Url::parse(base).map_err(|_| invalid())?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" || url.scheme() == "http" && local)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid());
    }
    url.path_segments_mut()
        .map_err(|_| invalid())?
        .pop_if_empty()
        .extend(["chat", "completions"]);
    Ok(url)
}

impl Model {
    pub fn from_env() -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let base = setting("OPENOTTER_BASE_URL");
        let model = setting("OPENOTTER_MODEL");
        let api_key = setting("OPENOTTER_API_KEY");
        let extras = setting("OPENOTTER_MODELS");
        let demo = base.is_empty() && model.is_empty() && api_key.is_empty() && extras.is_empty();
        let mut models = Vec::new();
        for name in std::iter::once(model.as_str()).chain(extras.split(',').map(str::trim)) {
            if name.len() > 256 || name.contains(char::is_control) {
                return Err("模型名称无效".into());
            }
            if !name.is_empty() && !models.iter().any(|m| m == name) {
                models.push(name.to_string());
            }
        }
        let endpoint = if demo {
            None
        } else if base.is_empty() || model.is_empty() {
            return Err("请同时设置 OPENOTTER_BASE_URL 和 OPENOTTER_MODEL".into());
        } else {
            Some(endpoint(&base)?)
        };
        Ok(Self {
            info: Info {
                demo,
                models,
                provider: if demo {
                    "本地演示"
                } else {
                    "OpenAI 兼容接口"
                }
                .to_owned(),
                model: if demo { "echo".to_owned() } else { model },
            },
            client: Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(90))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            endpoint,
            api_key,
            requests: Semaphore::new(8),
        })
    }

    pub fn check_model(&self, name: &str) -> Result<()> {
        if !name.is_empty() && !self.info.models.iter().any(|m| m == name) {
            return Err(Error::bad("此模型未启用，请编辑助手并选择可用模型"));
        }
        Ok(())
    }

    pub async fn reply(&self, bot: &Bot, history: &[Message], input: &str) -> Result<String> {
        self.check_model(&bot.model)?;
        let model = if bot.model.is_empty() {
            &self.info.model
        } else {
            &bot.model
        };
        let Some(url) = &self.endpoint else {
            return Ok(format!(
                "【演示回显 · {}】{}",
                bot.name,
                input.chars().take(12_000).collect::<String>()
            ));
        };
        let _permit = self
            .requests
            .try_acquire()
            .map_err(|_| Error::limited("模型请求过多，请稍后再试"))?;
        let mut messages = vec![json!({
            "role": "system",
            "content": format!("你是团队中的 {}。\n{}\n\n长期记忆：\n{}", bot.name, bot.instructions, bot.memory)
        })];
        // Keep recent history within a bounded prompt even for long group conversations.
        let mut budget: usize = 48_000;
        let mut recent = Vec::new();
        for m in history.iter().rev().take(40) {
            let Some(remaining) = budget.checked_sub(m.content.chars().count()) else {
                break;
            };
            budget = remaining;
            let content = if m.role == "assistant" {
                format!("[{}] {}", m.author, m.content)
            } else {
                m.content.clone()
            };
            recent.push(json!({"role": m.role, "content": content}));
        }
        messages.extend(recent.into_iter().rev());
        messages.push(json!({"role":"user", "content":input}));
        let mut request = self.client.post(url.clone()).json(&json!({
            "model": model, "messages": messages, "stream": false
        }));
        if !self.api_key.is_empty() {
            request = request.bearer_auth(&self.api_key);
        }
        let mut response = request.send().await.map_err(|e| {
            if e.is_timeout() {
                Error::provider("模型请求超时")
            } else {
                Error::provider("无法连接模型服务，请检查服务端配置")
            }
        })?;
        if !response.status().is_success() {
            return Err(Error::provider(format!(
                "模型服务返回 HTTP {}",
                response.status().as_u16()
            )));
        }
        let invalid = || Error::provider("模型返回内容无效或过长");
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| invalid())? {
            if body.len() + chunk.len() > 2_000_000 {
                return Err(invalid());
            }
            body.extend_from_slice(&chunk);
        }
        let doc: Value = serde_json::from_slice(&body).map_err(|_| invalid())?;
        doc.pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty() && s.chars().count() <= 100_000)
            .map(str::to_owned)
            .ok_or_else(invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_address_keeps_path_and_rejects_plaintext_remote() {
        assert_eq!(
            endpoint("https://example.org/ai/v1/").unwrap().as_str(),
            "https://example.org/ai/v1/chat/completions"
        );
        assert!(endpoint("http://127.0.0.1:11434/v1").is_ok());
        assert!(endpoint("http://example.org/v1").is_err());
        assert!(endpoint("https://example.org/v1?token=x").is_err());
    }
}
