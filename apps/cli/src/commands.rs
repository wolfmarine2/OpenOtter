use std::io::{self, IsTerminal, Read};

use clap::Subcommand;
use openotter_protocol::{Bot, Chat, Info, Message, Page, Routine, Run, User};
use serde::Serialize;
use serde_json::json;

use crate::{Api, Result, clean, password, prompt};

#[derive(Subcommand)]
pub enum Command {
    /// 登录并进入交互模式
    Login,
    /// 查看演示模式、默认模型和可选模型
    Info,
    /// 管理机器人
    #[command(subcommand)]
    Bot(Bots),
    /// 管理会话及查看历史消息
    #[command(subcommand)]
    Chat(Chats),
    /// 向已有会话发送一条消息，文本为 - 时读取标准输入
    Ask { chat_id: i64, text: String },
    /// 管理用户，需要超级管理员权限
    #[command(subcommand)]
    Admin(Admin),
    /// 查看或运行定时任务
    #[command(subcommand)]
    Routine(Routines),
    /// 查看私有工作区内的页面
    #[command(subcommand)]
    Page(Pages),
}

#[derive(Subcommand)]
pub enum Bots {
    /// 列出机器人
    List,
    /// 创建机器人并设置角色指令及可选记忆
    Create {
        name: String,
        instructions: String,
        #[arg(long, default_value = "")]
        memory: String,
        /// 可用模型 ID，省略时跟随实例默认设置
        #[arg(long, default_value = "")]
        model: String,
    },
}

#[derive(Subcommand)]
pub enum Chats {
    /// 列出会话
    List,
    /// 创建会话，按回复顺序给出参与的机器人 ID
    Create {
        title: String,
        #[arg(required = true, num_args = 1..=8)]
        bot_ids: Vec<i64>,
    },
    /// 查看历史消息并连续对话
    Open { chat_id: i64 },
    /// 只读取历史消息
    History { chat_id: i64 },
}

#[derive(Subcommand)]
pub enum Admin {
    /// 列出用户和角色
    List,
    /// 新用户密码通过隐藏提示或 OPENOTTER_NEW_PASSWORD 读取
    Create {
        username: String,
        /// 授予新用户超级管理员权限
        #[arg(long)]
        superadmin: bool,
    },
}

#[derive(Subcommand)]
pub enum Routines {
    /// 列出定时任务和启用状态
    List,
    /// 创建任务，默认暂停。间隔单位为分钟
    Create {
        name: String,
        bot_id: i64,
        minutes: i64,
        prompt: String,
        /// 按指定间隔自动执行
        #[arg(long)]
        enable: bool,
    },
    /// 立即执行一次并显示结果
    Run { id: i64 },
}

#[derive(Subcommand)]
pub enum Pages {
    /// 列出页面
    List,
    /// 创建私有页面，正文为 - 时读取标准输入
    Create { title: String, content: String },
    /// 读取页面正文
    Get { id: i64 },
}

fn text_or_pipe(text: String, max_chars: u64) -> Result<String> {
    if text != "-" {
        return Ok(text);
    }
    if io::stdin().is_terminal() {
        return Err("请通过管道输入内容，或直接传入文本".into());
    }
    // Limit memory even for an unbounded input stream, without silently truncating text.
    let mut bytes = Vec::new();
    io::stdin()
        .take(4 * max_chars + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > 4 * max_chars {
        return Err(format!("输入超过 {max_chars} 个字符").into());
    }
    Ok(String::from_utf8(bytes)?)
}

fn show<T: Serialize + ?Sized>(
    json: bool,
    value: &T,
    render: impl FnOnce(&T) -> String,
) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string(value)?);
    } else {
        println!("{}", clean(&render(value)));
    }
    Ok(())
}

fn list<T: Serialize>(json: bool, data: &[T], row: impl Fn(&T) -> String) -> Result<()> {
    if !json && data.is_empty() {
        eprintln!("暂无数据");
        return Ok(());
    }
    show(json, data, |rows| {
        rows.iter().map(row).collect::<Vec<_>>().join("\n")
    })
}

fn bot(b: &Bot) -> String {
    format!("{}\t{}", b.id, b.name)
}

fn chat(c: &Chat) -> String {
    format!("{}\t{}\t机器人 {:?}", c.id, c.title, c.bot_ids)
}

fn user(u: &User) -> String {
    let state = if u.enabled { "启用" } else { "停用" };
    format!("{}\t{}\t{}\t{}", u.id, u.username, u.role, state)
}

fn message(m: &Message) -> String {
    format!("[{}] {}", m.author, m.content)
}

fn routine(r: &Routine) -> String {
    let state = if r.enabled { "启用" } else { "停用" };
    format!(
        "{}\t{}\t每 {} 分钟\t{}",
        r.id, r.name, r.interval_minutes, state
    )
}

fn page(p: &Page) -> String {
    format!("{}\t{}", p.id, p.title)
}

fn history(api: &Api, id: i64, json: bool) -> Result<()> {
    let messages: Vec<Message> = api.get(&format!("/chats/{id}/messages"))?;
    list(json, &messages, message)
}

fn ask(api: &Api, id: i64, content: &str, json: bool) -> Result<()> {
    let turn: Vec<Message> = api.post(
        &format!("/chats/{id}/messages"),
        json!({ "content": content }),
    )?;
    show(json, &turn, |messages| {
        messages
            .iter()
            .filter(|m| m.role == "assistant")
            .map(message)
            .collect::<Vec<_>>()
            .join("\n")
    })
}

fn conversation(api: &Api, id: i64) -> Result<()> {
    history(api, id, false)?;
    eprintln!("输入消息后按回车发送，/exit 结束会话。");
    while let Some(text) = prompt("我 > ")? {
        match text.as_str() {
            "/exit" => break,
            "" => continue,
            _ => {
                if let Err(error) = ask(api, id, &text, false) {
                    eprintln!("{}", clean(&error.to_string()));
                }
            }
        }
    }
    Ok(())
}

impl Command {
    pub fn interactive(&self) -> bool {
        matches!(self, Self::Login | Self::Chat(Chats::Open { .. }))
    }

    pub fn run(self, api: &Api, json: bool) -> Result<()> {
        match self {
            Self::Login => show(json, &api.user, user),
            Self::Info => show(json, &api.get::<Info>("/info")?, |info| {
                if info.demo {
                    "演示模式，仅回显输入".to_string()
                } else {
                    format!(
                        "默认模型 {}\n可用模型 {}",
                        info.model,
                        info.models.join("、")
                    )
                }
            }),
            Self::Bot(Bots::List) => list(json, &api.get::<Vec<Bot>>("/bots")?, bot),
            Self::Bot(Bots::Create {
                name,
                instructions,
                memory,
                model,
            }) => {
                let body = json!({ "name": name, "instructions": instructions, "memory": memory, "model": model });
                show(json, &api.post("/bots", body)?, bot)
            }
            Self::Chat(Chats::List) => list(json, &api.get::<Vec<Chat>>("/chats")?, chat),
            Self::Chat(Chats::Create { title, bot_ids }) => {
                let body = json!({ "title": title, "bot_ids": bot_ids });
                show(json, &api.post("/chats", body)?, chat)
            }
            Self::Chat(Chats::Open { chat_id }) => conversation(api, chat_id),
            Self::Chat(Chats::History { chat_id }) => history(api, chat_id, json),
            Self::Ask { chat_id, text } => ask(api, chat_id, &text_or_pipe(text, 12_000)?, json),
            Self::Admin(Admin::List) => list(json, &api.get::<Vec<User>>("/admin/users")?, user),
            Self::Admin(Admin::Create {
                username,
                superadmin,
            }) => {
                let role = if superadmin { "superadmin" } else { "user" };
                let password = password("OPENOTTER_NEW_PASSWORD", "新用户密码 > ", true)?;
                let body = json!({ "username": username, "role": role, "password": password });
                show(json, &api.post("/admin/users", body)?, user)
            }
            Self::Routine(Routines::List) => {
                let routines: Vec<Routine> = api.get("/routines")?;
                list(json, &routines, routine)
            }
            Self::Routine(Routines::Create {
                name,
                bot_id,
                minutes,
                prompt,
                enable,
            }) => {
                let body = json!({
                    "name": name, "bot_id": bot_id, "interval_minutes": minutes,
                    "prompt": prompt, "enabled": enable,
                });
                show(json, &api.post("/routines", body)?, routine)
            }
            Self::Routine(Routines::Run { id }) => {
                let run: Run = api.post(&format!("/routines/{id}/run"), json!({}))?;
                show(json, &run, |r| format!("[{}] {}", r.status, r.output))?;
                if run.status == "error" {
                    return Err("任务执行失败".into());
                }
                Ok(())
            }
            Self::Page(Pages::Create { title, content }) => {
                let body = json!({ "title": title, "content": text_or_pipe(content, 100_000)? });
                show(json, &api.post("/pages", body)?, page)
            }
            Self::Page(Pages::List) => list(json, &api.get::<Vec<Page>>("/pages")?, page),
            Self::Page(Pages::Get { id }) => {
                let pages: Vec<Page> = api.get("/pages")?;
                let page = pages.iter().find(|p| p.id == id).ok_or("找不到该页面")?;
                show(json, page, |p| format!("{}\n\n{}", p.title, p.content))
            }
        }
    }
}
