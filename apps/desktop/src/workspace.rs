use crate::{
    api::{Request, Resource, Summary, Todo, Update, Workspace},
    editor::Dialog,
    theme::{
        BLUE, INK, LINE, MUTED, PAPER, RED, TINT, card, danger, hint, primary, timestamp, title,
    },
};
use eframe::egui::{
    self, Align, Color32, Context, Frame, Label, Layout, RichText, ScrollArea, TextEdit,
    TextureHandle, Ui, vec2,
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
    quotes: HashMap<i64, i64>,
    search: String,
    participant: Option<i64>,
    inspector_closed: bool,
    collapsed: bool,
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
        let request = data.chats.first().map(|c| Request::Messages(c.id));
        Self {
            data,
            ui: Interface {
                request,
                ..Default::default()
            },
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
            Update::Settings(prefs) => data.settings = prefs,
            Update::Todo(todo) => {
                data.board.todos.retain(|item| item.id != todo.id);
                data.board.todos.insert(0, todo);
                data.board.todos.sort_by_key(|item| item.done);
            }
            Update::Reacted(id, reaction) => {
                if let Some(m) = self.messages.iter_mut().find(|m| m.id == id) {
                    m.reaction = reaction;
                }
            }
            Update::Forwarded(id, bot) => {
                if let Some(m) = self.messages.iter_mut().find(|m| m.id == id) {
                    m.forwarded_to = Some(bot);
                }
                ui.request = Some(Request::Refresh);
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
                Resource::Todo(id) => data.board.todos.retain(|item| item.id != id),
                Resource::Bot(id) => {
                    data.bots.retain(|b| b.id != id);
                    data.board.todos.retain(|item| item.bot_id != id);
                }
                Resource::Chat(id) => {
                    data.chats.retain(|c| c.id != id);
                    ui.drafts.remove(&id);
                    ui.quotes.remove(&id);
                    data.board.summaries.retain(|item| item.id != id);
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
                mark_read(data, id, &messages);
                self.messages = messages;
            }
            Update::Sent(id, messages) => {
                ui.drafts.remove(&id);
                ui.quotes.remove(&id);
                mark_read(data, id, &messages);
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
            .exact_width(if self.ui.collapsed { 62. } else { 252. })
            .resizable(false)
            .frame(Frame::new().fill(PAPER).inner_margin(10))
            .show(ctx, |ui| {
                if disabled {
                    ui.disable();
                }
                self.sidebar(ui, logo);
            });
        if let View::Chat(id) = self.ui.view
            && !self.ui.inspector_closed
        {
            egui::SidePanel::right("inspector")
                .exact_width(if ctx.screen_rect().width() > 1160. {
                    296.
                } else {
                    218.
                })
                .resizable(false)
                .frame(Frame::new().fill(Color32::WHITE).inner_margin(14))
                .show(ctx, |ui| {
                    if disabled {
                        ui.disable();
                    }
                    self.inspector(ui, id);
                });
        }
        egui::CentralPanel::default()
            .frame(Frame::central_panel(&ctx.style()).inner_margin(15))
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
        if self.ui.collapsed {
            if ui.button("›").on_hover_text("展开侧栏").clicked() {
                self.ui.collapsed = false;
            }
            return;
        }
        ui.horizontal(|ui| {
            if ui.button("‹").on_hover_text("收起侧栏").clicked() {
                self.ui.collapsed = true;
            }
            ui.image((logo.id(), vec2(24., 24.)));
            ui.label(RichText::new("OpenOtter").size(17.).strong());
            ui.menu_button("＋", |ui| {
                if ui.button("新建助手").clicked() {
                    self.ui.dialog = Some(Dialog::bot(None));
                    ui.close_menu();
                }
                if let Some(bot) = self.data.bots.first()
                    && ui.button("新建对话").clicked()
                {
                    self.ui.dialog = Some(Dialog::chat(None, Some(bot.id)));
                    ui.close_menu();
                }
                ui.hyperlink_to(
                    "管理空间 ↗",
                    format!("{}/#settings/spaces", self.data.server),
                );
            });
        });
        ui.add(
            TextEdit::singleline(&mut self.ui.search)
                .hint_text("搜索助手或会话")
                .desired_width(f32::INFINITY)
                .margin(7.),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = 8.;
            for (name, target) in [
                ("助手", View::Bots),
                ("例行任务", View::Routines),
                ("页面", View::Pages),
            ] {
                ui.selectable_value(&mut self.ui.view, target, name);
            }
        });
        let admin = self.data.me.role == "superadmin";
        let height = (ui.available_height() - if admin { 111. } else { 68. }).max(80.);
        ScrollArea::vertical()
            .id_salt("recents")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                let data = &self.data;
                let search = self.ui.search.trim().to_lowercase();
                let compact = data.settings.density == "compact";
                let mut pinned = Vec::new();
                let summaries = &data.board.summaries;
                for group in data.board.spaces.iter().map(Some).chain([None]) {
                    let mut heading = false;
                    for bot in data.bots.iter().rev() {
                        let member = data
                            .board
                            .spaces
                            .iter()
                            .find(|s| s.bot_ids.contains(&bot.id));
                        if member.map(|s| &s.name) != group.map(|s| &s.name) {
                            continue;
                        }
                        let direct = data.chats.iter().find(|c| c.bot_ids == [bot.id]);
                        let summary = direct.and_then(|c| summaries.iter().find(|s| s.id == c.id));
                        let preview = summary
                            .map(|s| s.preview.as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or(&bot.instructions);
                        if !bot.name.to_lowercase().contains(&search)
                            && !preview.to_lowercase().contains(&search)
                        {
                            continue;
                        }
                        if !heading {
                            ui.add_space(10.);
                            ui.label(hint(group.map_or("未分配", |s| &s.name)));
                            heading = true;
                        }
                        if let Some(c) = direct {
                            pinned.push(c.id);
                        }
                        let active = direct.is_some_and(|c| self.ui.view == View::Chat(c.id));
                        let color = space_color(group.map_or("orange", |s| &s.color));
                        let row = Contact {
                            name: &bot.name,
                            preview,
                            color,
                            active,
                            compact,
                            unread: summary.is_some_and(|s| s.unread),
                        };
                        if row.show(ui) {
                            self.ui.request = Some(match direct {
                                Some(c) => Request::Messages(c.id),
                                None => Request::Save(
                                    Resource::Chat(0),
                                    serde_json::json!({"title":bot.name, "bot_ids":[bot.id]}),
                                ),
                            });
                        }
                    }
                }
                let mut heading = false;
                for c in &data.chats {
                    if pinned.contains(&c.id) {
                        continue;
                    }
                    let summary = summaries.iter().find(|s| s.id == c.id);
                    let preview = summary.map_or("", |s| s.preview.as_str());
                    if !c.title.to_lowercase().contains(&search)
                        && !preview.to_lowercase().contains(&search)
                    {
                        continue;
                    }
                    if !heading {
                        ui.add_space(10.);
                        ui.label(hint("群聊和其他会话"));
                        heading = true;
                    }
                    let row = Contact {
                        name: &c.title,
                        preview,
                        color: BLUE,
                        compact,
                        active: self.ui.view == View::Chat(c.id),
                        unread: summary.is_some_and(|s| s.unread),
                    };
                    if row.show(ui) {
                        self.ui.request = Some(Request::Messages(c.id));
                    }
                }
            });
        ui.separator();
        if admin
            && navigation(
                ui,
                "用户管理",
                matches!(self.ui.view, View::Users | View::Audit),
            )
        {
            self.ui.request = Some(Request::Users);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = 7.;
            if ui
                .button("账户")
                .on_hover_text(&self.data.me.username)
                .clicked()
            {
                self.ui.view = View::Profile;
            }
            ui.hyperlink_to("连接应用 ↗", format!("{}/#apps", self.data.server));
            if ui.button("设置").clicked() {
                self.ui.dialog = Some(Dialog::settings(&self.data.server, &self.data.settings));
            }
        });
    }

    fn inspector(&mut self, ui: &mut Ui, id: i64) {
        let data = &self.data;
        let Some(chat) = data.chats.iter().find(|c| c.id == id) else {
            return;
        };
        let members = &chat.bot_ids;
        let selected = self.ui.participant.filter(|v| members.contains(v));
        let Some(bot_id) = selected.or_else(|| members.first().copied()) else {
            return;
        };
        let Some(bot) = data.bots.iter().find(|b| b.id == bot_id) else {
            return;
        };
        ui.horizontal(|ui| {
            if ui.button("编辑助手").clicked() {
                self.ui.dialog = Some(Dialog::bot(Some(bot)));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("×").on_hover_text("关闭详情").clicked() {
                    self.ui.inspector_closed = true;
                }
            });
        });
        ScrollArea::vertical()
            .id_salt(("bot", bot_id))
            .show(ui, |ui| {
                let space = data
                    .board
                    .spaces
                    .iter()
                    .find(|s| s.bot_ids.contains(&bot_id));
                let color = space_color(space.map_or("orange", |s| &s.color));
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(56., 56.), egui::Sense::hover());
                    avatar(ui, rect.center(), color, 2.);
                    ui.heading(&bot.name);
                    if members.len() > 1 {
                        ui.menu_button("切换助手", |ui| {
                            for member in &data.bots {
                                if members.contains(&member.id) && ui.button(&member.name).clicked()
                                {
                                    self.ui.participant = Some(member.id);
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                });
                ui.add_space(12.);
                ui.label(hint("电脑"));
                Frame::new()
                    .fill(PAPER)
                    .inner_margin(12)
                    .corner_radius(15)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(hint("管理这位助手可用的文本资料。"));
                        ui.hyperlink_to(
                            "打开文件工作区 ↗",
                            format!("{}/#computer/{bot_id}", data.server),
                        );
                    });
                ui.add_space(8.);
                ui.label(hint("例行任务"));
                if ui.button("＋ 新建例行任务").clicked() {
                    self.ui.dialog = Some(Dialog::routine(None, bot_id));
                }
                for job in data.routines.iter().filter(|r| r.bot_id == bot_id) {
                    if ui.link(&job.name).clicked() {
                        self.ui.dialog = Some(Dialog::routine(Some(job), bot_id));
                    }
                }
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    ui.label(hint("待办"));
                    if ui.button("＋").on_hover_text("新建待办").clicked() {
                        self.ui.dialog = Some(Dialog::Todo(Todo {
                            id: 0,
                            bot_id,
                            title: String::new(),
                            details: String::new(),
                            done: false,
                        }));
                    }
                });
                for item in data.board.todos.iter().filter(|t| t.bot_id == bot_id) {
                    Frame::new()
                        .fill(PAPER)
                        .inner_margin(10)
                        .corner_radius(14)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let mut changed = item.clone();
                            if ui.checkbox(&mut changed.done, &item.title).changed() {
                                self.ui.request = Some(Dialog::Todo(changed).submit());
                            }
                            if !item.details.is_empty() {
                                ui.label(hint(&item.details));
                            }
                            ui.horizontal(|ui| {
                                if ui.small_button("编辑").clicked() {
                                    self.ui.dialog = Some(Dialog::Todo(item.clone()));
                                }
                                if ui.small_button("删除").clicked() {
                                    self.ui.dialog = Some(Dialog::Delete(
                                        Resource::Todo(item.id),
                                        item.title.clone(),
                                    ));
                                }
                            });
                        });
                }
            });
    }

    fn bots(&mut self, ui: &mut Ui) {
        if heading(ui, "我的助手", "新建助手") {
            self.ui.dialog = Some(Dialog::bot(None));
        }
        if self.data.bots.is_empty() {
            card().fill(TINT).show(ui, |ui| {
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
        ui.horizontal(|ui| {
            let width = ui.available_width();
            let label = Label::new(title(&chat.title))
                .truncate()
                .sense(egui::Sense::click());
            if ui
                .add_sized([width - 90., 32.], label)
                .on_hover_text("切换助手详情")
                .clicked()
            {
                self.ui.inspector_closed = !self.ui.inspector_closed;
            }
            ui.menu_button("•••", |ui| {
                if ui.button("助手详情").clicked() {
                    self.ui.inspector_closed = !self.ui.inspector_closed;
                    ui.close_menu();
                }
                if ui.button("编辑对话").clicked() {
                    self.ui.dialog = Some(Dialog::chat(Some(chat), None));
                    ui.close_menu();
                }
                if ui.add(danger("删除")).clicked() {
                    self.ui.dialog = Some(Dialog::Delete(Resource::Chat(id), chat.title.clone()));
                    ui.close_menu();
                }
            });
        });
        let height = (ui.available_height() - 155.).max(100.);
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
                    let layout = if mine {
                        Layout::right_to_left(Align::Min)
                    } else {
                        Layout::left_to_right(Align::Min)
                    };
                    let width = ui.available_width() * 0.78;
                    ui.with_layout(layout, |ui| {
                        Frame::new()
                            .fill(if mine { BLUE } else { PAPER })
                            .corner_radius(18)
                            .inner_margin(13)
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width(width);
                                    let fg = if mine { Color32::WHITE } else { INK };
                                    let muted = if mine { TINT } else { MUTED };
                                    if !mine && chat.bot_ids.len() > 1 {
                                        ui.strong(&msg.author);
                                    }
                                    if let Some(quote) = msg.reply_to.and_then(|target| {
                                        self.messages.iter().find(|m| m.id == target)
                                    }) {
                                        let excerpt =
                                            quote.content.chars().take(64).collect::<String>();
                                        ui.label(hint(format!("↳ {excerpt}")).color(muted));
                                    }
                                    let label = RichText::new(&msg.content).color(fg);
                                    ui.add(Label::new(label).wrap().selectable(true));
                                    if let Some(bot) = self
                                        .data
                                        .bots
                                        .iter()
                                        .find(|b| Some(b.id) == msg.forwarded_to)
                                    {
                                        ui.label(hint(format!("已发给 {}", bot.name)).color(muted));
                                    }
                                    if !msg.reaction.is_empty() {
                                        ui.colored_label(fg, &msg.reaction);
                                    }
                                });
                            });
                        ui.push_id(("actions", msg.id), |ui| {
                            ui.menu_button("…", |ui| {
                                ui.label(hint(timestamp(msg.created_at)));
                                if ui.button("复制").clicked() {
                                    ui.ctx().copy_text(msg.content.clone());
                                    ui.close_menu();
                                }
                                if ui.button("引用回复").clicked() {
                                    self.ui.quotes.insert(id, msg.id);
                                    ui.close_menu();
                                }
                                let reacted = !msg.reaction.is_empty();
                                if ui
                                    .button(if reacted { "移除表情" } else { "点赞" })
                                    .clicked()
                                {
                                    let reaction = if reacted { "" } else { "👍" };
                                    self.ui.request = Some(Request::React(msg.id, reaction.into()));
                                    ui.close_menu();
                                }
                                if ui.button("存为页面").clicked() {
                                    self.ui.dialog = Some(Dialog::Page {
                                        id: 0,
                                        title: chat.title.clone(),
                                        content: msg.content.clone(),
                                    });
                                    ui.close_menu();
                                }
                                ui.menu_button("转发给助手", |ui| {
                                    for b in &self.data.bots {
                                        if ui.button(&b.name).clicked() {
                                            self.ui.request = Some(Request::Forward(msg.id, b.id));
                                            ui.close_menu();
                                        }
                                    }
                                });
                            });
                        });
                    });
                }
            });
        if let Some(quote) = self.ui.quotes.get(&id)
            && let Some(msg) = self.messages.iter().find(|m| m.id == *quote)
        {
            ui.horizontal(|ui| {
                if ui.button("×").on_hover_text("取消引用").clicked() {
                    self.ui.quotes.remove(&id);
                }
                ui.add(Label::new(hint(format!("引用 · {}", msg.content))).truncate());
            });
        }
        let draft = self.ui.drafts.entry(id).or_default();
        Frame::new()
            .stroke(egui::Stroke::new(1_f32, LINE))
            .corner_radius(22)
            .inner_margin(10)
            .show(ui, |ui| {
                let input = ScrollArea::vertical()
                    .max_height(54.)
                    .id_salt(("draft", id))
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(draft)
                                .id_salt(("input", id))
                                .frame(false)
                                .desired_width(f32::INFINITY)
                                .desired_rows(1)
                                .hint_text(format!("给 {} 发消息", chat.title)),
                        )
                    })
                    .inner;
                ui.horizontal(|ui| {
                    ui.menu_button("@", |ui| {
                        for bot in &self.data.bots {
                            if chat.bot_ids.contains(&bot.id) && ui.button(&bot.name).clicked() {
                                draft.push_str(&format!("@{} ", bot.name));
                                ui.close_menu();
                            }
                        }
                    });
                    ui.label(hint("Ctrl / ⌘ + Enter"));
                    let ready = !draft.trim().is_empty();
                    let clicked = ui
                        .with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_enabled(ready, primary("发送")).clicked()
                        })
                        .inner;
                    if ready
                        && (clicked
                            || (input.has_focus()
                                && ui.input_mut(|i| {
                                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)
                                })))
                    {
                        let reply = self.ui.quotes.get(&id).copied();
                        self.ui.request = Some(Request::Send(id, draft.clone(), reply));
                    }
                });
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
                        "success" => ("已完成", BLUE),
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
                        if u.enabled { BLUE } else { RED },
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
                ui.colored_label(BLUE, &entry.action);
                ui.label(&entry.target);
            });
            ui.separator();
        }
    }

    fn profile(&mut self, ui: &mut Ui) {
        if heading(ui, "我的账户", "设置") {
            self.ui.dialog = Some(Dialog::settings(&self.data.server, &self.data.settings));
        }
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

fn mark_read(data: &mut Workspace, id: i64, messages: &[Message]) {
    data.board.summaries.retain(|s| s.id != id);
    if let Some(msg) = messages.last() {
        data.board.summaries.push(Summary {
            id,
            preview: msg.content.chars().take(180).collect(),
            unread: false,
        });
    }
}

fn space_color(name: &str) -> Color32 {
    match name {
        "green" => Color32::from_rgb(37, 176, 95),
        "orange" => Color32::from_rgb(255, 119, 18),
        "pink" => Color32::from_rgb(240, 95, 167),
        "teal" => Color32::from_rgb(18, 169, 167),
        "purple" => Color32::from_rgb(162, 117, 252),
        _ => BLUE,
    }
}

fn avatar(ui: &Ui, center: egui::Pos2, color: Color32, scale: f32) {
    let paint = ui.painter();
    let point = |x, y| center + vec2(x, y) * scale;
    let body = egui::Rect::from_center_size(point(0., 3.), vec2(29., 15.) * scale);
    paint.rect_filled(body, 7, color);
    paint.circle_filled(point(-4., -3.), 7. * scale, color);
    paint.circle_filled(point(4., -5.), 8. * scale, color);
    for x in [-3.5, 3.5] {
        paint.line_segment(
            [point(x, -2.), point(x + 0.3, 4.)],
            egui::Stroke::new(2. * scale, Color32::WHITE),
        );
    }
}

struct Contact<'a> {
    name: &'a str,
    preview: &'a str,
    color: Color32,
    active: bool,
    compact: bool,
    unread: bool,
}

impl Contact<'_> {
    fn show(&self, ui: &mut Ui) -> bool {
        let height = if self.compact { 44. } else { 57. };
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click());
        if self.active || response.hovered() || response.has_focus() {
            let fill = if self.active { 228 } else { 236 };
            ui.painter().rect_filled(rect, 13, Color32::from_gray(fill));
        }
        let center = rect.left_center();
        avatar(ui, center + vec2(24., 0.), self.color, 1.);
        let mut clip = rect;
        clip.max.x -= 20.;
        let paint = ui.painter().with_clip_rect(clip);
        paint.text(
            center + vec2(48., -10.),
            egui::Align2::LEFT_CENTER,
            self.name,
            egui::FontId::proportional(15.),
            INK,
        );
        paint.text(
            center + vec2(48., 10.),
            egui::Align2::LEFT_CENTER,
            self.preview
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(70)
                .collect::<String>(),
            egui::FontId::proportional(13.),
            MUTED,
        );
        if self.unread {
            ui.painter()
                .circle_filled(rect.right_center() - vec2(11., 0.), 4., BLUE);
        }
        response.on_hover_text(self.name).clicked()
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
    let button = egui::Button::new(RichText::new(label).color(BLUE))
        .min_size(vec2(ui.available_width(), 34.))
        .truncate()
        .frame(active)
        .fill(if active { TINT } else { PAPER });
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
            board: Default::default(),
            settings: Default::default(),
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
        assert!(chat.contains_key("待办"));
        assert!(chat.contains_key("＋ 新建例行任务"));
        let dash = app.dashboard.as_mut().unwrap();
        dash.apply(Update::Todo(Todo {
            id: 3,
            bot_id: 1,
            title: "准备材料".into(),
            details: String::new(),
            done: false,
        }));
        assert_eq!(dash.data.board.todos.len(), 1);
        dash.apply(Update::Deleted(Resource::Todo(3)));
        assert!(dash.data.board.todos.is_empty());
        dash.data.me.role = "user".into();
        dash.ui.view = View::Bots;
        assert!(!render(&mut app, &ctx, vec![]).contains_key("用户管理"));
    }
}
