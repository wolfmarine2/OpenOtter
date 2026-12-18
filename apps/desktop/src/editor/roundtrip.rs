//! Runs the desktop forms and background HTTP worker against a disposable server.
use super::*;
use crate::api::{Update, worker};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

struct LocalServer(Child);

impl Drop for LocalServer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "set OPENOTTER_TEST_SERVER_BIN to the absolute path of a built server"]
fn desktop_server_roundtrip() {
    let bin = std::env::var_os("OPENOTTER_TEST_SERVER_BIN").expect("OPENOTTER_TEST_SERVER_BIN");
    let password = "only-for-this-temporary-test";
    let mut server = LocalServer(
        Command::new(bin)
            .env("OPENOTTER_DB", ":memory:")
            .env("OPENOTTER_BIND", "127.0.0.1:0")
            .env("OPENOTTER_ADMIN_USERNAME", "admin")
            .env("OPENOTTER_ADMIN_PASSWORD", password)
            .env_remove("OPENOTTER_BASE_URL")
            .env_remove("OPENOTTER_API_KEY")
            .env_remove("OPENOTTER_MODEL")
            .env_remove("OPENOTTER_MODELS")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut greeting = String::new();
    BufReader::new(server.0.stdout.take().unwrap())
        .read_line(&mut greeting)
        .unwrap();
    let address = greeting
        .split_whitespace()
        .last()
        .expect("server did not start");
    assert!(address.starts_with("127.0.0.1:"));

    let (tx, requests) = mpsc::channel();
    let (updates, rx) = mpsc::channel();
    let worker = std::thread::spawn(move || worker(Default::default(), requests, updates));
    let send = |request| {
        tx.send(request).unwrap();
        rx.recv_timeout(Duration::from_secs(20)).unwrap().unwrap()
    };
    let login = send(Request::Login {
        server: format!("http://{address}"),
        username: "admin".into(),
        password: password.into(),
    });
    assert!(
        matches!(login, Update::Synced(data) if data.info.demo && data.me.role == "superadmin")
    );
    let bot = Dialog::Bot {
        id: 0,
        name: "测试助手".into(),
        model: String::new(),
        instructions: "回答问题".into(),
        memory: "测试".into(),
    };
    let Update::Bot(bot) = send(bot.submit()) else {
        panic!()
    };
    let chat = Dialog::Chat {
        id: 0,
        title: "测试会话".into(),
        ids: vec![bot.id],
    };
    let Update::Chat(chat) = send(chat.submit()) else {
        panic!()
    };
    assert!(
        matches!(send(Request::Send(chat.id, "你好".into(), None)), Update::Sent(_, turn) if turn.len() == 2 && turn[1].author == bot.name)
    );
    let Update::History(_, messages) = send(Request::Messages(chat.id)) else {
        panic!()
    };
    let original = messages[1].id;
    assert!(matches!(
        send(Request::React(original, "👍".into())),
        Update::Reacted(_, _)
    ));
    assert!(
        matches!(send(Request::Send(chat.id, "继续".into(), Some(original))), Update::Sent(_, turn) if turn[0].reply_to == Some(original))
    );
    let todo = Dialog::Todo(Todo {
        id: 0,
        title: "核对结果".into(),
        details: "查看所有测试".into(),
        bot_id: bot.id,
        done: false,
    });
    let Update::Todo(todo) = send(todo.submit()) else {
        panic!()
    };
    assert!(
        matches!(send(Request::Refresh), Update::Synced(w) if w.board.todos[0].id == todo.id && !w.board.summaries[0].unread)
    );
    assert!(matches!(
        send(Request::Delete(Resource::Todo(todo.id))),
        Update::Deleted(Resource::Todo(_))
    ));
    assert!(
        matches!(send(Request::Settings(json!({"density":"compact"}))), Update::Settings(p) if p.density == "compact")
    );
    let job = Dialog::Routine {
        id: 0,
        name: "测试任务".into(),
        bot: bot.id,
        prompt: "任务".into(),
        minutes: 60,
        enabled: false,
    };
    let Update::Routine(job) = send(job.submit()) else {
        panic!()
    };
    assert!(matches!(send(Request::RunNow(job.id)), Update::Ran(run) if run.status == "success"));
    let page = Dialog::Page {
        id: 0,
        title: "测试页面".into(),
        content: "内容".into(),
    };
    let Update::Page(page) = send(page.submit()) else {
        panic!()
    };
    assert!(
        matches!(send(Dialog::Share(page.id, true).submit()), Update::Page(p) if p.share_id.is_some())
    );
    assert!(
        matches!(send(Dialog::Share(page.id, false).submit()), Update::Page(p) if p.share_id.is_none())
    );
    assert!(matches!(send(Request::Users), Update::Users(users) if users.len() == 1));
    assert!(matches!(send(Request::Audit), Update::Audit(log) if !log.is_empty()));
    assert!(matches!(send(Request::Logout), Update::LoggedOut));
    drop(tx);
    worker.join().unwrap();
}
