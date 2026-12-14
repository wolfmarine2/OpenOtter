# OpenOtter 终端客户端

在服务器或没有桌面环境的机器上，用 `openotter` 管理机器人、连续对话、运行任务和读写页面。它和 Web、桌面客户端共用账户与数据。

## 连接

先按[项目说明](../../README.md)启动服务。在仓库根目录执行以下命令安装客户端并登录。

```sh
cargo install --locked --path apps/cli
openotter -u admin
```

也可以直接运行 `cargo run --locked -p openotter-cli -- -u admin`。默认连接 `http://127.0.0.1:3000`，可用 `--server https://otter.example.org` 或 `OPENOTTER_SERVER` 指定其他服务。远程连接必须使用 HTTPS。请使用可信服务的根地址，客户端不会跟随重定向。

## 交互模式

执行 `openotter` 或 `openotter login`。按提示输入用户名和密码，密码不会回显。先创建两个机器人，再将返回的 ID 填入会话。这里假设机器人 ID 为 1、2，会话 ID 为 1。

```text
bot create 编辑 "检查文章逻辑，指出具体问题" --memory "读者是初学者"
bot create 校对 "检查错别字和标点"
bot list
chat create "文稿讨论" 1 2
chat list
chat open 1
@编辑 请解释什么是开源协议
/exit
chat history 1
exit
```

输入 `info` 查看模型列表。创建助手时可用 `--model` 指定列表中的模型 ID，省略时跟随实例默认设置。

聊天中输入 `/exit` 回到命令行。输入 `help` 查看命令，`help chat create` 查看参数，`exit` 注销。多词参数用引号包裹。交互模式只解析客户端命令，不执行系统命令。

## 单次命令

在系统终端也能直接执行命令，每次登录后执行一次操作，结束时请求注销。示例中的数字需要换成对应的资源 ID。

```sh
export OPENOTTER_USER=admin
openotter ask 1 "请列出三条修改建议"
openotter routine create "每日选题" 1 1440 "给出三个开源技术选题"
openotter routine list
openotter routine run 1
openotter page create "笔记" "先读文档，再看示例。"
openotter page list
openotter page get 1
openotter admin create alice
openotter admin list
```

- 任务默认暂停，`routine run` 手动执行一次。添加 `routine create` 的 `--enable` 选项可按分钟间隔自动运行。页面默认私有，使用 Web 或桌面端管理分享。
- 只有超级管理员可以使用 `admin` 命令。`admin create` 默认创建普通用户，添加 `--superadmin` 可授予管理权限。设置新密码时需要输入两次。

## 脚本

非交互调用可由密钥管理器注入 `OPENOTTER_USER` 和 `OPENOTTER_PASSWORD`。创建用户还需注入 `OPENOTTER_NEW_PASSWORD`。请勿将密码写入命令、脚本或版本库。客户端不会将会话令牌写到磁盘。

```sh
openotter --json bot list
printf '%s\n' '给这份草稿写一个标题。' | openotter --json ask 1 -
openotter --json page create "草稿" - < draft.md
```

`--json` 仅用于单次命令，标准输出为 JSON，诊断信息写入标准错误。请求失败或任务执行失败时返回非零状态码。`ask` 返回本轮用户消息和机器人回复的数组。JSON 可能包含机器人记忆、页面正文和分享标识，请避免将其写入公开日志。
