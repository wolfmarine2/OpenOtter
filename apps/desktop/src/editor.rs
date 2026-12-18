use crate::{
    api::{Preferences, Request, Resource, Todo},
    theme::{RED, card, danger, field, hint, multiline, primary},
};
use eframe::egui::{self, Modal, ScrollArea, Ui};
use openotter_protocol::{Bot, Chat, Page, Routine, User};
use serde_json::json;

pub enum Dialog {
    Todo(Todo),
    Settings {
        server: String,
        tab: usize,
        display_name: String,
        email: String,
        memory: String,
        model: String,
        compact: bool,
    },
    Bot {
        id: i64,
        name: String,
        model: String,
        instructions: String,
        memory: String,
    },
    Chat {
        id: i64,
        title: String,
        ids: Vec<i64>,
    },
    Routine {
        id: i64,
        name: String,
        bot: i64,
        prompt: String,
        minutes: i64,
        enabled: bool,
    },
    Page {
        id: i64,
        title: String,
        content: String,
    },
    User {
        id: i64,
        username: String,
        password: String,
        admin: bool,
        enabled: bool,
    },
    Password {
        current: String,
        new: String,
    },
    Delete(Resource, String),
    Share(i64, bool),
}

impl Dialog {
    pub fn settings(server: &str, prefs: &Preferences) -> Self {
        Self::Settings {
            server: server.to_owned(),
            tab: 0,
            display_name: prefs.display_name.clone(),
            email: prefs.email.clone(),
            memory: prefs.memory.clone(),
            model: prefs.model.clone(),
            compact: prefs.density == "compact",
        }
    }

    pub fn bot(bot: Option<&Bot>) -> Self {
        Self::Bot {
            id: bot.map_or(0, |b| b.id),
            name: bot.map(|b| b.name.clone()).unwrap_or_default(),
            model: bot.map(|b| b.model.clone()).unwrap_or_default(),
            instructions: bot.map(|b| b.instructions.clone()).unwrap_or_default(),
            memory: bot.map(|b| b.memory.clone()).unwrap_or_default(),
        }
    }

    pub fn chat(chat: Option<&Chat>, selected: Option<i64>) -> Self {
        Self::Chat {
            id: chat.map_or(0, |c| c.id),
            title: chat.map(|c| c.title.clone()).unwrap_or_default(),
            ids: chat
                .map(|c| c.bot_ids.clone())
                .unwrap_or_else(|| selected.into_iter().collect()),
        }
    }

    pub fn routine(routine: Option<&Routine>, default_bot: i64) -> Self {
        Self::Routine {
            id: routine.map_or(0, |r| r.id),
            name: routine.map(|r| r.name.clone()).unwrap_or_default(),
            bot: routine.map_or(default_bot, |r| r.bot_id),
            prompt: routine.map(|r| r.prompt.clone()).unwrap_or_default(),
            minutes: routine.map_or(60, |r| r.interval_minutes),
            enabled: routine.is_none_or(|r| r.enabled),
        }
    }

    pub fn page(page: Option<&Page>) -> Self {
        Self::Page {
            id: page.map_or(0, |p| p.id),
            title: page.map(|p| p.title.clone()).unwrap_or_default(),
            content: page.map(|p| p.content.clone()).unwrap_or_default(),
        }
    }

    pub fn user(user: Option<&User>) -> Self {
        Self::User {
            id: user.map_or(0, |u| u.id),
            username: user.map(|u| u.username.clone()).unwrap_or_default(),
            password: String::new(),
            admin: user.is_some_and(|u| u.role == "superadmin"),
            enabled: user.is_none_or(|u| u.enabled),
        }
    }

    fn heading(&self) -> &'static str {
        match self {
            Self::Todo(t) if t.id == 0 => "新建待办",
            Self::Todo(_) => "编辑待办",
            Self::Settings { .. } => "设置",
            Self::Bot { id: 0, .. } => "新建助手",
            Self::Bot { .. } => "编辑助手",
            Self::Chat { id: 0, .. } => "新建对话",
            Self::Chat { .. } => "编辑对话",
            Self::Routine { id: 0, .. } => "新建任务",
            Self::Routine { .. } => "编辑任务",
            Self::Page { id: 0, .. } => "新建页面",
            Self::Page { .. } => "编辑页面",
            Self::User { id: 0, .. } => "添加用户",
            Self::User { .. } => "管理用户",
            Self::Password { .. } => "修改密码",
            Self::Delete(..) => "确认删除",
            Self::Share(_, true) => "公开分享页面",
            Self::Share(_, false) => "关闭分享",
        }
    }

    fn fields(&mut self, ui: &mut Ui, bots: &[Bot], models: &[String]) {
        match self {
            Self::Todo(item) => {
                field(ui, &mut item.title, "待办标题", false);
                multiline(ui, &mut item.details, "详情", 6);
                ui.checkbox(&mut item.done, "已完成");
            }
            Self::Settings {
                server,
                tab,
                display_name,
                email,
                memory,
                model,
                compact,
            } => {
                let tabs = [
                    ("通用", "general"),
                    ("模型", "models"),
                    ("审批", "approvals"),
                    ("保管库", "vault"),
                    ("电脑和手机", "devices"),
                    ("组织", "organization"),
                    ("空间", "spaces"),
                    ("记忆", "memory"),
                    ("语音", "voice"),
                    ("用量", "usage"),
                    ("实验室", "labs"),
                    ("更新", "updates"),
                ];
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(138.);
                        ui.spacing_mut().item_spacing.y = 4.;
                        for (index, (name, _)) in tabs.iter().enumerate() {
                            ui.selectable_value(tab, index, *name);
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        let (name, route) = tabs[*tab];
                        ui.heading(name);
                        match route {
                            "general" => {
                                field(ui, display_name, "显示名称", false);
                                field(ui, email, "邮箱", false);
                                ui.checkbox(compact, "紧凑侧栏");
                            }
                            "models" => {
                                ui.radio_value(model, String::new(), "跟随实例设置");
                                for name in models {
                                    ui.radio_value(model, name.clone(), name);
                                }
                            }
                            "memory" => multiline(ui, memory, "所有助手共享的记忆", 6),
                            _ => {
                                ui.label(hint(format!("在浏览器中管理「{name}」。")));
                            }
                        }
                        ui.add_space(12.);
                        ui.label(hint("浏览器使用独立登录。更改后请同步工作区。"));
                        ui.hyperlink_to("打开完整设置 ↗", format!("{server}/#settings/{route}"));
                    });
                });
            }
            Self::Bot {
                name,
                model,
                instructions,
                memory,
                ..
            } => {
                field(ui, name, "助手名称（不可包含空格或 @）", false);
                if !model.is_empty() || !models.is_empty() {
                    ui.label("模型");
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(model, String::new(), "实例默认");
                        for choice in models {
                            ui.radio_value(model, choice.clone(), choice);
                        }
                    });
                }
                multiline(ui, instructions, "指令", 4);
                multiline(ui, memory, "长期记忆（可选）", 3);
            }
            Self::Chat { title, ids, .. } => {
                field(ui, title, "对话名称", false);
                ui.label("选择 1–8 位助手，按选择顺序回复");
                for bot in bots {
                    let mut selected = ids.contains(&bot.id);
                    let order = ids
                        .iter()
                        .position(|&id| id == bot.id)
                        .map(|i| format!("{} · ", i + 1))
                        .unwrap_or_default();
                    if ui
                        .add_enabled(
                            selected || ids.len() < 8,
                            egui::Checkbox::new(&mut selected, format!("{order}{}", bot.name)),
                        )
                        .changed()
                    {
                        if selected {
                            ids.push(bot.id);
                        } else {
                            ids.retain(|&id| id != bot.id);
                        }
                    }
                }
            }
            Self::Routine {
                name,
                bot,
                prompt,
                minutes,
                enabled,
                ..
            } => {
                field(ui, name, "任务名称", false);
                ui.label("执行助手");
                ui.horizontal_wrapped(|ui| {
                    for b in bots {
                        ui.radio_value(bot, b.id, &b.name);
                    }
                });
                multiline(ui, prompt, "任务指令", 4);
                ui.horizontal(|ui| {
                    ui.label("每隔");
                    ui.add(egui::DragValue::new(minutes).range(1..=525_600));
                    ui.label("分钟运行");
                    ui.checkbox(enabled, "启用定时执行");
                });
            }
            Self::Page { title, content, .. } => {
                field(ui, title, "页面标题", false);
                multiline(ui, content, "正文", 10);
            }
            Self::User {
                id,
                username,
                password,
                admin,
                enabled,
            } => {
                if *id == 0 {
                    field(
                        ui,
                        username,
                        "用户名（3–48 位英文字母、数字、点、下划线或短横线）",
                        false,
                    );
                    field(ui, password, "初始密码（12–256 个字符）", true);
                } else {
                    ui.label(format!("用户  {username}"));
                    field(ui, password, "重置密码（留空保留原有密码）", true);
                    ui.checkbox(enabled, "启用账户");
                }
                ui.checkbox(admin, "超级管理员");
                ui.label(hint("超级管理员可管理本实例的所有账户并查看审计记录。"));
            }
            Self::Password { current, new } => {
                field(ui, current, "当前密码", true);
                field(ui, new, "新密码（12–256 个字符）", true);
                ui.label(hint("修改成功后，所有设备都需要重新登录。"));
            }
            Self::Delete(_, name) => {
                ui.label(format!("确定删除「{name}」及相关记录？删除后无法恢复。"));
            }
            Self::Share(_, publish) => {
                ui.label(if *publish {
                    "任何获得链接的人都可以阅读页面和后续更新。请先移除敏感信息。"
                } else {
                    "原分享链接将失效。再次分享时会生成新链接。"
                });
            }
        }
    }

    pub fn submit(&self) -> Request {
        match self {
            Self::Todo(item) => Request::Save(Resource::Todo(item.id), json!(item)),
            Self::Settings {
                display_name,
                email,
                memory,
                model,
                compact,
                ..
            } => Request::Settings(json!({
                "display_name":display_name, "email":email, "memory":memory, "model":model,
                "density": if *compact { "compact" } else { "comfortable" }
            })),
            Self::Bot {
                id,
                name,
                model,
                instructions,
                memory,
            } => Request::Save(
                Resource::Bot(*id),
                json!({"name":name, "model":model, "instructions":instructions, "memory":memory}),
            ),
            Self::Chat { id, title, ids } => {
                Request::Save(Resource::Chat(*id), json!({"title":title, "bot_ids":ids}))
            }
            Self::Routine {
                id,
                name,
                bot,
                prompt,
                minutes,
                enabled,
            } => Request::Save(
                Resource::Routine(*id),
                json!({"name":name, "bot_id":bot, "prompt":prompt, "interval_minutes":minutes,"enabled":enabled}),
            ),
            Self::Page { id, title, content } => Request::Save(
                Resource::Page(*id),
                json!({"title":title, "content":content}),
            ),
            Self::User {
                id,
                username,
                password,
                admin,
                enabled,
            } => {
                let role = if *admin { "superadmin" } else { "user" };
                let body = if *id == 0 {
                    json!({"username":username,"password":password,"role":role})
                } else {
                    let mut patch = json!({"role":role,"enabled":enabled});
                    if !password.is_empty() {
                        patch["password"] = json!(password);
                    }
                    patch
                };
                Request::Save(Resource::User(*id), body)
            }
            Self::Password { current, new } => {
                Request::ChangePassword(json!({"current_password":current, "password":new}))
            }
            Self::Delete(resource, _) => Request::Delete(*resource),
            Self::Share(id, shared) => Request::Share(*id, *shared),
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        bots: &[Bot],
        models: &[String],
        busy: bool,
        error: Option<&str>,
    ) -> (bool, Option<Request>) {
        let mut cancel = false;
        let mut submit = false;
        let heading = self.heading();
        let dialog = Modal::new(heading.into())
            .frame(card().inner_margin(24))
            .show(ctx, |ui| {
                let settings = matches!(self, Self::Settings { .. });
                ui.set_width(if settings { 730. } else { 470. });
                ui.heading(heading);
                ui.separator();
                if busy {
                    ui.disable();
                }
                ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() - 260.)
                    .show(ui, |ui| {
                        self.fields(ui, bots, models);
                    });
                if let Some(message) = error {
                    ui.colored_label(RED, message);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    let button = match self {
                        Self::Delete(..) => danger("删除"),
                        Self::Share(..) => primary("确认"),
                        _ => primary("保存"),
                    };
                    submit = ui.add(button).clicked();
                    cancel = ui.button("取消").clicked();
                    if busy {
                        ui.spinner();
                    }
                });
            });
        let close = !busy && (cancel || dialog.should_close());
        (close, submit.then(|| self.submit()))
    }
}

#[cfg(test)]
mod roundtrip;
