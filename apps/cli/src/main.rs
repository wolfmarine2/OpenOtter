mod api;
mod commands;

use std::{
    env,
    io::{self, IsTerminal, Write},
    process::ExitCode,
};

use clap::Parser;

use api::Api;
use commands::Command;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// OpenOtter 终端客户端。省略命令可进入交互模式。
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// OpenOtter 服务地址
    #[arg(
        long,
        env = "OPENOTTER_SERVER",
        default_value = "http://127.0.0.1:3000",
        hide_env_values = true
    )]
    server: String,
    /// 登录用户名，密码通过隐藏提示或 OPENOTTER_PASSWORD 读取
    #[arg(short, long, env = "OPENOTTER_USER", hide_env_values = true)]
    user: Option<String>,
    /// 单次命令以 JSON 输出，便于脚本处理
    #[arg(long)]
    json: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Parser)]
#[command(name = "openotter")]
struct Line {
    #[command(subcommand)]
    command: Command,
}

// Treat server output (especially model replies) as text, never terminal commands.
fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

fn prompt(label: &str) -> Result<Option<String>> {
    eprint!("{label}");
    io::stderr().flush()?;
    let mut input = String::new();
    let len = io::stdin().read_line(&mut input)?;
    Ok((len != 0).then(|| input.trim().to_owned()))
}

fn password(key: &str, label: &str, confirm: bool) -> Result<String> {
    match env::var(key) {
        Ok(secret) => Ok(secret),
        Err(env::VarError::NotPresent) if io::stdin().is_terminal() => {
            let secret = rpassword::prompt_password(label)?;
            if confirm && rpassword::prompt_password("再次输入密码 > ")? != secret {
                return Err("两次密码不一致".into());
            }
            Ok(secret)
        }
        _ => Err(format!("请在终端中输入密码或设置 {key}").into()),
    }
}

fn shell(api: &Api) -> Result<()> {
    eprintln!(
        "已登录 {}（{}）。输入 help 查看命令，exit 退出。",
        clean(&api.user.username),
        clean(&api.user.role)
    );
    while let Some(line) = prompt("openotter > ")? {
        match line.as_str() {
            "" => continue,
            "exit" | "quit" => break,
            _ => {}
        }
        let Some(words) = shlex::split(&line) else {
            eprintln!("请检查引号或转义符。");
            continue;
        };
        match Line::try_parse_from(std::iter::once("openotter".to_string()).chain(words)) {
            Ok(line) => {
                if let Err(error) = line.command.run(api, false) {
                    eprintln!("{}", clean(&error.to_string()));
                }
            }
            Err(help) => help.print()?,
        }
    }
    Ok(())
}

fn run(cli: Cli) -> Result<()> {
    let command = cli.command.unwrap_or(Command::Login);
    if cli.json && command.interactive() {
        return Err("--json 仅支持单次命令".into());
    }
    let username = match cli.user {
        Some(name) => name,
        None if io::stdin().is_terminal() => prompt("用户名 > ")?.ok_or("未输入用户名")?,
        None => return Err("请设置 --user 或 OPENOTTER_USER".into()),
    };
    let api = Api::login(
        &cli.server,
        &username,
        &password("OPENOTTER_PASSWORD", "登录密码 > ", false)?,
    )?;
    let result = match command {
        Command::Login => shell(&api),
        other => other.run(&api, cli.json),
    };
    if let Err(error) = api.logout() {
        eprintln!("未能确认注销 · {}", clean(&error.to_string()));
    }
    result
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("错误 · {}", clean(&error.to_string()));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn parse_commands() {
        Cli::command().debug_assert();
        Line::command().debug_assert();
        let cmd = Cli::try_parse_from(["openotter", "chat", "open", "5"]).unwrap();
        assert!(cmd.command.unwrap().interactive());
        assert!(Cli::try_parse_from(["openotter", "--password", "no"]).is_err());
    }

    #[test]
    fn remove_terminal_controls_preserve_lines() {
        assert_eq!(clean("你好\x1b[33m\x07\n再见\r"), "你好[33m\n再见");
    }
}
