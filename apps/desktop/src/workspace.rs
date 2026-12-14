use crate::{
    api::{Request, Resource, Update, Workspace},
    editor::Dialog,
    theme::{MINT, MUTED, PAPER, RED, TEAL, card, danger, hint, primary, timestamp, title},
};
use eframe::egui::{
    self, Align, Context, Frame, Label, Layout, RichText, ScrollArea, TextEdit, TextureHandle, Ui,
    vec2,
};
use openotter_protocol::{Audit, Message, Run, User};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
enum View {
    #[default]
    Bots,
    Chat(i64),
    Routines,
    Runs(i64),
    Pages,
    Page(i64),
    Users,
    Audit,
    Profile,
}

#[derive(Default)]
struct Interface {
    view: View,
    dialog: Option<Dialog>,
    request: Option<Request>,
    drafts: HashMap<i64, String>,
}

pub struct Dashboard {
    data: Box<Workspace>,
    ui: Interface,
    messages: Vec<Message>,
    runs: Vec<Run>,
    users: Vec<User>,
    audit: Vec<Audit>,
}

impl Dashboard {
    pub fn new(data: Box<Workspace>) -> Self {
        Self {
            data,
            ui: Interface::default(),
            messages: Vec::new(),
            runs: Vec::new(),
            users: Vec::new(),
            audit: Vec::new(),
        }
    }

    pub fn apply(&mut self, update: Update) {
        self.ui.dialog = None;
        let data = &mut self.data;
        let ui = &mut self.ui;
        match update {
            Update::Synced(fresh) => {
                *data = fresh;
                ui.drafts
                    .retain(|id, _| data.chats.iter().any(|c| c.id == *id));
                match ui.view {
                    View::Chat(id) if data.chats.iter().any(|c| c.id == id) => {
                        ui.request = Some(Request::Messages(id))
                    }
                    View::Page(id) if data.pages.iter().any(|p| p.id == id) => (),
                    View::Runs(id) if data.routines.iter().any(|r| r.id == id) => {
                        ui.request = Some(Request::Runs(id))
                    }
                    View::Chat(_) | View::Page(_) | View::Runs(_) => ui.view = View::Bots,
                    View::Users | View::Audit if data.me.role != "superadmin" => {
                        ui.view = View::Bots
                    }
                    View::Users => ui.request = Some(Request::Users),
                    View::Audit => ui.request = Some(Request::Audit),
                    _ => (),
                }
            }
            Update::Bot(bot) => {
                data.bots.retain(|b| b.id != bot.id);
                data.bots.insert(0, bot);
                ui.view = View::Bots;
            }
            Update::Chat(chat) => {
                if ui.view != View::Chat(chat.id) {
                    self.messages.clear();
                }
                data.chats.retain(|c| c.id != chat.id);
                ui.view = View::Chat(chat.id);
                data.chats.insert(0, chat);
            }
            Update::Routine(r) => {
                data.routines.retain(|x| x.id != r.id);
                data.routines.insert(0, r);
                ui.view = View::Routines;
            }
            Update::Page(page) => {
                data.pages.retain(|x| x.id != page.id);
                ui.view = View::Page(page.id);
                data.pages.insert(0, page);
            }
            Update::User(user) => {
                self.users.retain(|x| x.id != user.id);
                self.users.insert(0, user);
            }
            Update::Deleted(resource) => match resource {
                Resource::Bot(id) => data.bots.retain(|b| b.id != id),
                Resource::Chat(id) => {
                    data.chats.retain(|c| c.id != id);
                    ui.drafts.remove(&id);
                    self.messages.clear();
                    ui.view = View::Bots;
                }
                Resource::Routine(id) => {
                    data.routines.retain(|r| r.id != id);
                    ui.view = View::Routines;
                }
                Resource::Page(id) => {
                    data.pages.retain(|p| p.id != id);
                    ui.view = View::Pages;
                }
                Resource::User(_) => unreachable!("accounts can only be disabled"),
            },
            Update::History(id, messages) => {
                ui.view = View::Chat(id);
                self.messages = messages;
            }
            Update::Sent(id, messages) => {
                ui.drafts.remove(&id);
                self.messages.extend(messages);
                if let Some(i) = data.chats.iter().position(|c| c.id == id) {
                    let chat = data.chats.remove(i);
                    data.chats.insert(0, chat);
                }
            }
            Update::Runs(id, runs) => {
                ui.view = View::Runs(id);
                self.runs = runs;
            }
            Update::Ran(run) => {
                ui.view = View::Runs(run.routine_id);
                ui.request = Some(Request::Runs(run.routine_id));
                self.runs = vec![run];
            }
            Update::Users(users) => {
                self.users = users;
                ui.view = View::Users;
            }
            Update::Audit(entries) => {
                self.audit = entries;
                ui.view = View::Audit;
            }
            Update::PasswordChanged | Update::LoggedOut => {
                unreachable!("processed before rendering")
            }
        }
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        logo: &TextureHandle,
        busy: bool,
        notice: &mut Option<String>,
    ) -> Option<Request> {
        let disabled = busy || self.ui.dialog.is_some() || self.ui.request.is_some();
        egui::SidePanel::left("navigation")
            .exact_width(218.)
            .resizable(false)
            .frame(Frame::new().fill(PAPER).inner_margin(16))
            .show(ctx, |ui| {
                if disabled {
                    ui.disable();
                }
                self.sidebar(ui, logo);
            });
        egui::CentralPanel::default()
            .frame(Frame::central_panel(&ctx.style()).inner_margin(24))
            .show(ctx, |ui| {
                if disabled {
                    ui.disable();
                }
                ui.horizontal(|ui| {
                    ui.label(hint(if self.data.info.demo {
                        "演示模式 · 尚未连接模型".to_string()
                    } else {
                        format!("{} · {}", self.data.info.provider, self.data.info.model)
                    }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if busy {
                            ui.spinner();
                            ui.label(hint("正在处理…"));
                        } else if ui.button("同步工作区").clicked() {
                            self.ui.request = Some(Request::Refresh);
                        }
                    });
                });
                if self.ui.dialog.is_none()
                    && let Some(message) = notice.as_deref()
                {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(RED, message);
                        ui.button("关闭").clicked()
                    })
                    .inner
                    .then(|| notice.take());
                }
                ui.separator();
                if let View::Chat(id) = self.ui.view {
                    self.chat(ui, id);
                } else {
                    ScrollArea::vertical()
                        .id_salt(self.ui.view)
                        .auto_shrink([false, false])
                        .show(ui, |ui| match self.ui.view {
                            View::Bots => self.bots(ui),
                            View::Routines => self.routines(ui),
                            View::Runs(id) => self.runs(ui, id),
                            View::Pages => self.pages(ui),
                            View::Page(id) => self.page(ui, id),
                            View::Users => self.users(ui),
                            View::Audit => self.audit(ui),
                            View::Profile => self.profile(ui),
                            View::Chat(_) => unreachable!(),
                        });
                }
            });
        if let Some(dialog) = &mut self.ui.dialog {
            let (close, request) = dialog.show(
                ctx,
                &self.data.bots,
                &self.data.info.models,
                busy,
                notice.as_deref(),
            );
            if close {
                self.ui.dialog = None;
                *notice = None;
            } else {
                self.ui.request = request;
            }
        }
        self.ui.request.take()
    }

    fn sidebar(&mut self, ui: &mut Ui, logo: &TextureHandle) {
        ui.horizontal(|ui| {
            ui.image((logo.id(), vec2(36., 36.)));
            ui.label(RichText::new("OpenOtter").size(21.).strong());
        });
        ui.add_space(8.);
        let first = self.data.bots.first().map(|b| b.id);
        if ui
            .add(primary("＋  新建对话").min_size(vec2(ui.available_width(), 40.)))
            .clicked()
        {
            self.ui.dialog = Some(if first.is_none() {
                Dialog::bot(None)
            } else {
                Dialog::chat(None, first)
            });
        }
        let active = self.ui.view;
        for (name, target, selected) in [
            ("我的助手", View::Bots, active == View::Bots),
            (
                "定时任务",
                View::Routines,
                matches!(active, View::Routines | View::Runs(_)),
            ),
            (
                "页面",
                View::Pages,
                matches!(active, View::Pages | View::Page(_)),
            ),
        ] {
            if navigation(ui, name, selected) {
                self.ui.view = target;
            }
        }
        ui.separator();
        ui.label(hint("最近对话"));
        let admin = self.data.me.role == "superadmin";
        let height = (ui.available_height() - if admin { 115. } else { 70. }).max(80.);
        ScrollArea::vertical()
            .id_salt("recents")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.data.chats.is_empty() {
                    ui.label(hint("暂无对话"));
                }
                for chat in &self.data.chats {
                    if navigation(ui, &chat.title, active == View::Chat(chat.id)) {
                        self.ui.request = Some(Request::Messages(chat.id));
                    }
                }
            });
        ui.separator();
        if admin && navigation(ui, "用户管理", matches!(active, View::Users | View::Audit)) {
            self.ui.request = Some(Request::Users);
        }
        if navigation(
            ui,
            &format!("账户  ·  {}", self.data.me.username),
            active == View::Profile,
        ) {
            self.ui.view = View::Profile;
        }
    }

    fn bots(&mut self, ui: &mut Ui) {
        if heading(ui, "我的助手", "新建助手") {
            self.ui.dialog = Some(Dialog::bot(None));
        }
        if self.data.bots.is_empty() {
            card().fill(MINT).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(title("创建第一位助手"));
                ui.label("为助手设置名称、工作指令和长期记忆，再邀请一位或多位助手加入对话。");
            });
        }
        for b in &self.data.bots {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(title(&b.name));
                if !b.model.is_empty() {
                    ui.label(hint(format!("模型  ·  {}", b.model)));
                }
                ui.add(Label::new(&b.instructions).truncate())
                    .on_hover_text(&b.instructions);
                if !b.memory.is_empty() {
                    ui.add(Label::new(hint(format!("记忆  ·  {}", b.memory))).truncate());
                }
                ui.horizontal(|ui| {
                    if ui.add(primary("开始对话")).clicked() {
                        self.ui.dialog = Some(Dialog::chat(None, Some(b.id)));
                    }
                    if ui.button("编辑").clicked() {
                        self.ui.dialog = Some(Dialog::bot(Some(b)));
                    }
                    if ui.add(danger("删除")).clicked() {
                        self.ui.dialog = Some(Dialog::Delete(Resource::Bot(b.id), b.name.clone()));
                    }
                });
            });
        }
    }

    fn chat(&mut self, ui: &mut Ui, id: i64) {
        let Some(chat) = self.data.chats.iter().find(|c| c.id == id) else {
            return;
        };
        let names: Vec<_> = chat
            .bot_ids
            .iter()
            .filter_map(|id| self.data.bots.iter().find(|b| b.id == *id))
            .map(|b| format!("@{}", b.name))
            .collect();
        ui.horizontal(|ui| {
            ui.add_sized(
                [ui.available_width() - 180., 32.],
                Label::new(title(&chat.title)).truncate(),
            )
            .on_hover_text(&chat.title);
            if ui.button("编辑对话").clicked() {
                self.ui.dialog = Some(Dialog::chat(Some(chat), None));
            }
            if ui.add(danger("删除")).clicked() {
                self.ui.dialog = Some(Dialog::Delete(Resource::Chat(id), chat.title.clone()));
            }
        });
        let names = names.join("   ");
        ui.add(Label::new(hint(&names)).truncate())
            .on_hover_text(names);
        let height = (ui.available_height() - 150.).max(110.);
        ScrollArea::vertical()
            .id_salt(("chat", id))
            .max_height(height)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if self.messages.is_empty() {
                    ui.add_space(24.);
                    ui.label(title("开始新的对话"));
                    ui.label(hint(
                        "默认由所有助手依次回答。输入 @助手名 并加空格，即可指定回复人。",
                    ));
                }
                for msg in &self.messages {
                    let mine = msg.role == "user";
                    card().fill(if mine { MINT } else { PAPER }).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&msg.author).strong().color(TEAL));
                            ui.label(hint(timestamp(msg.created_at)));
                            if ui.small_button("复制").clicked() {
                                ui.ctx().copy_text(msg.content.clone());
                            }
                            if !mine && ui.small_button("存为页面").clicked() {
                                self.ui.dialog = Some(Dialog::Page {
                                    id: 0,
                                    title: chat.title.clone(),
                                    content: msg.content.clone(),
                                });
                            }
                        });
                        ui.add(Label::new(&msg.content).wrap().selectable(true));
                    });
                }
            });
        ui.separator();
        let draft = self.ui.drafts.entry(id).or_default();
        let input = ScrollArea::vertical()
            .max_height(74.)
            .id_salt(("draft", id))
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(draft)
                        .id_salt(("input", id))
                        .desired_width(f32::INFINITY)
                        .desired_rows(2)
                        .hint_text("输入消息，或使用 @ 指定助手")
                        .margin(9.),
                )
            })
            .inner;
        ui.horizontal(|ui| {
            let ready = !draft.trim().is_empty();
            let clicked = ui.add_enabled(ready, primary("发送")).clicked();
            ui.label(hint("Ctrl / ⌘ + Enter 发送"));
            if ready
                && (clicked
                    || (input.has_focus()
                        && ui.input_mut(|i| {
                            i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)
                        })))
            {
                self.ui.request = Some(Request::Send(id, draft.clone()));
            }
        });
    }

    fn routines(&mut self, ui: &mut Ui) {
        let default_bot = self.data.bots.first().map(|b| b.id);
        if heading(
            ui,
            "定时任务",
            if default_bot.is_some() {
                "新建任务"
            } else {
                "先创建助手"
            },
        ) {
            self.ui.dialog = Some(match default_bot {
                Some(id) => Dialog::routine(None, id),
                None => Dialog::bot(None),
            });
        }
        if self.data.routines.is_empty() {
            ui.label(hint(
                "创建定时任务，让助手按指定时间间隔运行。可在运行记录中查看结果。",
            ));
        }
        for r in &self.data.routines {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(title(&r.name));
                let name = self
                    .data
                    .bots
                    .iter()
                    .find(|b| b.id == r.bot_id)
                    .map(|b| b.name.as_str())
                    .unwrap_or("未知助手");
                let status = if r.enabled {
                    format!("下次运行 {}", timestamp(r.next_run))
                } else {
                    "已暂停".into()
                };
                ui.label(hint(format!(
                    "{name}  ·  每 {} 分钟  ·  {status}",
                    r.interval_minutes
                )));
                ui.add(Label::new(&r.prompt).truncate());
                ui.horizontal_wrapped(|ui| {
                    if ui.add(primary("立即运行")).clicked() {
                        self.ui.request = Some(Request::RunNow(r.id));
                    }
                    if ui.button("运行记录").clicked() {
                        self.ui.request = Some(Request::Runs(r.id));
                    }
                    if ui.button("编辑").clicked() {
                        self.ui.dialog = Some(Dialog::routine(Some(r), r.bot_id));
                    }
                    if ui.add(danger("删除")).clicked() {
                        self.ui.dialog =
                            Some(Dialog::Delete(Resource::Routine(r.id), r.name.clone()));
                    }
                });
            });
        }
    }

    fn runs(&mut self, ui: &mut Ui, id: i64) {
        if heading(ui, "运行记录", "返回任务列表") {
            self.ui.view = View::Routines;
        }
        if let Some(task) = self.data.routines.iter().find(|r| r.id == id) {
            ui.label(title(&task.name));
            ui.label(&task.prompt);
        }
        if self.runs.is_empty() {
            ui.label(hint("还没有运行记录"));
        }
        for run in &self.runs {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (status, color) = match run.status.as_str() {
                        "success" => ("已完成", TEAL),
                        "error" => ("运行失败", RED),
                        _ => ("运行中", MUTED),
                    };
                    ui.colored_label(color, status);
                    ui.label(hint(timestamp(run.created_at)));
                    if run.status == "success" && ui.small_button("存为页面").clicked() {
                        self.ui.dialog = Some(Dialog::Page {
                            id: 0,
                            title: format!("运行结果 {}", timestamp(run.created_at)),
                            content: run.output.clone(),
                        });
                    }
                });
                ui.label(&run.output);
            });
        }
    }

    fn pages(&mut self, ui: &mut Ui) {
        if heading(ui, "页面", "新建页面") {
            self.ui.dialog = Some(Dialog::page(None));
        }
        if self.data.pages.is_empty() {
            ui.label(hint(
                "从助手回复或任务结果创建页面，或在这里新建。默认仅自己可见。",
            ));
        }
        for p in &self.data.pages {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(title(&p.title));
                ui.add(Label::new(&p.content).truncate());
                ui.horizontal(|ui| {
                    if ui.add(primary("打开")).clicked() {
                        self.ui.view = View::Page(p.id);
                    }
                    let status = if p.share_id.is_some() {
                        "链接已公开"
                    } else {
                        "仅自己可见"
                    };
                    ui.label(hint(format!("{}  ·  {}", timestamp(p.updated_at), status)));
                });
            });
        }
    }

    fn page(&mut self, ui: &mut Ui, id: i64) {
        if heading(ui, "页面", "返回页面列表") {
            self.ui.view = View::Pages;
        }
        let Some(p) = self.data.pages.iter().find(|p| p.id == id) else {
            return;
        };
        ui.label(title(&p.title));
        ui.horizontal_wrapped(|ui| {
            if ui.button("编辑").clicked() {
                self.ui.dialog = Some(Dialog::page(Some(p)));
            }
            if let Some(key) = &p.share_id {
                let url = format!("{}/share/{key}", self.data.server);
                if ui.button("复制公开链接").on_hover_text(&url).clicked() {
                    ui.ctx().copy_text(url);
                }
                if ui.button("关闭分享").clicked() {
                    self.ui.dialog = Some(Dialog::Share(id, false));
                }
            } else if ui.button("分享").clicked() {
                self.ui.dialog = Some(Dialog::Share(id, true));
            }
            if ui.add(danger("删除")).clicked() {
                self.ui.dialog = Some(Dialog::Delete(Resource::Page(id), p.title.clone()));
            }
        });
        ui.separator();
        ui.add(Label::new(&p.content).wrap().selectable(true));
    }

    fn users(&mut self, ui: &mut Ui) {
        if heading(ui, "用户管理", "添加用户") {
            self.ui.dialog = Some(Dialog::user(None));
        }
        if ui.button("查看审计记录").clicked() {
            self.ui.request = Some(Request::Audit);
        }
        for u in &self.users {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(title(&u.username));
                ui.horizontal_wrapped(|ui| {
                    ui.label(hint(role(u)));
                    ui.colored_label(
                        if u.enabled { TEAL } else { RED },
                        if u.enabled { "已启用" } else { "已停用" },
                    );
                    ui.label(hint(timestamp(u.created_at)));
                    if u.id == self.data.me.id {
                        ui.label(hint("当前账户"));
                    } else if ui.button("管理").clicked() {
                        self.ui.dialog = Some(Dialog::user(Some(u)));
                    }
                });
            });
        }
    }

    fn audit(&mut self, ui: &mut Ui) {
        if heading(ui, "审计记录", "返回用户管理") {
            self.ui.request = Some(Request::Users);
        }
        for entry in &self.audit {
            ui.horizontal_wrapped(|ui| {
                ui.label(hint(timestamp(entry.created_at)));
                ui.label(&entry.actor);
                ui.colored_label(TEAL, &entry.action);
                ui.label(&entry.target);
            });
            ui.separator();
        }
    }

    fn profile(&mut self, ui: &mut Ui) {
        ui.heading("我的账户");
        ui.label(title(&self.data.me.username));
        ui.label(hint(role(&self.data.me)));
        ui.label(format!("服务器  ·  {}", self.data.server));
        ui.label(hint(format!(
            "OpenOtter Desktop  {}",
            env!("CARGO_PKG_VERSION")
        )));
        ui.horizontal(|ui| {
            if ui.button("修改密码").clicked() {
                self.ui.dialog = Some(Dialog::Password {
                    current: String::new(),
                    new: String::new(),
                });
            }
            if ui.add(danger("退出登录")).clicked() {
                self.ui.request = Some(Request::Logout);
            }
        });
    }
}

fn role(user: &User) -> &'static str {
    if user.role == "superadmin" {
        "超级管理员"
    } else {
        "普通用户"
    }
}

fn navigation(ui: &mut Ui, label: &str, active: bool) -> bool {
    let button = egui::Button::new(RichText::new(label).color(TEAL))
        .min_size(vec2(ui.available_width(), 34.))
        .truncate()
        .frame(active)
        .fill(if active { MINT } else { PAPER });
    ui.add(button).on_hover_text(label).clicked()
}

fn heading(ui: &mut Ui, heading: &str, action: &str) -> bool {
    ui.horizontal(|ui| {
        ui.heading(heading);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(primary(action)).clicked()
        })
        .inner
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::App;
    use egui::{Event, Pos2, RawInput, Rect, Shape};
    use openotter_protocol::{Bot, Chat, Info};

    fn render(app: &mut App, ctx: &Context, events: Vec<Event>) -> HashMap<String, Pos2> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(880., 640.))),
            events,
            ..Default::default()
        };
        let frame = ctx.run(input, |ctx| app.draw(ctx));
        let mut labels = HashMap::new();
        for shape in &frame.shapes {
            if let Shape::Text(text) = &shape.shape {
                let label = text.galley.text().to_string();
                let center = text.visual_bounding_rect().center();
                labels.insert(label, center);
            }
        }
        assert!(
            !ctx.tessellate(frame.shapes, frame.pixels_per_point)
                .is_empty()
        );
        labels
    }

    #[test]
    fn offscreen_login_and_workspace_navigation() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        let login = render(&mut app, &ctx, vec![]);
        assert!(login.contains_key("OpenOtter"));
        if app.font_loaded {
            assert!(
                ctx.fonts(|fonts| fonts.has_glyphs(&egui::FontId::proportional(16.), "登录工作区"))
            );
            assert!(login.contains_key("登录"));
        }
        let workspace = Workspace {
            server: "http://localhost:3000".into(),
            me: User {
                id: 1,
                username: "admin".into(),
                role: "superadmin".into(),
                enabled: true,
                created_at: 1,
            },
            info: Info {
                demo: true,
                provider: "本地演示".into(),
                model: "echo".into(),
                models: vec![],
            },
            bots: vec![Bot {
                id: 1,
                name: "小助手".into(),
                instructions: "进行测试".into(),
                model: String::new(),
                memory: String::new(),
                created_at: 1,
            }],
            chats: vec![],
            routines: vec![],
            pages: vec![],
        };
        app.apply(Ok(Update::Synced(Box::new(workspace))));
        let home = render(&mut app, &ctx, vec![]);
        let pos = home["开始对话"];
        assert!(home.contains_key("用户管理"));
        let mut events = vec![Event::PointerMoved(pos)];
        for pressed in [true, false] {
            events.push(Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
        }
        render(&mut app, &ctx, events);
        let modal = render(&mut app, &ctx, vec![]);
        assert!(modal.contains_key("对话名称"));
        let dash = app.dashboard.as_mut().unwrap();
        assert!(matches!(dash.ui.dialog, Some(Dialog::Chat { ref ids, .. }) if ids == &[1]));
        dash.apply(Update::Chat(Chat {
            id: 2,
            bot_ids: vec![1],
            title: "问答".into(),
            updated_at: 1,
        }));
        let chat = render(&mut app, &ctx, vec![]);
        assert!(chat["发送"].y < 640.);
        let dash = app.dashboard.as_mut().unwrap();
        dash.data.me.role = "user".into();
        dash.ui.view = View::Bots;
        assert!(!render(&mut app, &ctx, vec![]).contains_key("用户管理"));
    }
}
