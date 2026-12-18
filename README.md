# OpenOtter

[English](README.en.md) · [手机端效果](docs/images/mobile-v2.jpg) · [部署与备份](docs/deployment.md) · [API](docs/api.md) · [贡献指南](CONTRIBUTING.md)

OpenOtter 是一个可自托管的多用户 AI 助手工作区。用 Rust 编写的服务端、原生桌面客户端和命令行客户端共用一套协议。Web 应用随服务端一起发布，手机也可以直接使用。

![三栏工作区，示例对话来自本地测试数据](docs/images/workspace-v2.jpg)

你可以给写作助手和审稿助手分别设置角色、长期记忆和模型，在一个群聊中让它们依次处理同一篇稿件。用 `@审稿助手` 指定回复人。把满意的回复保存为页面后，可以通过可撤销的只读链接分享。

| 功能 | 使用方式 |
| --- | --- |
| 工作区 | 空间、助手分组、关键词搜索、未读标记、通知、按助手管理的待办和文件 |
| 消息 | 引用、表情、转发回执。Web 另有 Markdown、文本附件、听写与朗读 |
| 个人设置 | 主题、图标、密度、语言、时区、模型、共享记忆、设备、组织、用量与版本检查 |
| 连接应用 | [公开 GitHub 仓库查询、出站 Webhook 审批和加密凭据](docs/integrations.md) |
| 超级管理员 | 初始化首个账号，创建用户、调整角色、停用账户、重置他人密码、查看审计日志 |
| 多用户隔离 | 助手、聊天记录、任务和页面按账号存储。管理接口不提供其他用户的工作区内容 |
| 模型和记忆 | 部署者配置 OpenAI 兼容接口与模型列表，用户为每位助手选择模型并维护记忆 |
| 单聊和群聊 | 1 至 8 位助手，按参与顺序回复，支持点名。任一模型失败时整轮消息不写入 |
| 定时任务 | 设置分钟间隔、暂停、手动执行、查阅运行结果。关闭客户端后任务仍由服务端执行 |
| 页面 | 新建、编辑、分享和撤销，支持把回复另存为页面 |
| 多端 | 中文 Web、可安装的 PWA、Rust 原生桌面客户端和 CLI 共用一个服务端 |

## 快速开始

首次启动需要一个 12 至 256 个字符的管理员密码，默认用户名为 `admin`。系统不开放自助注册。

### 使用预构建镜像

```bash
docker pull ghcr.io/wolfmarine2/openotter:0.2.0
read -rsp '设置初始管理员密码：' OPENOTTER_ADMIN_PASSWORD && echo
OPENOTTER_ADMIN_PASSWORD="$OPENOTTER_ADMIN_PASSWORD" docker run -d --name openotter \
  -e OPENOTTER_ADMIN_PASSWORD -p 127.0.0.1:3000:3000 \
  -v openotter-data:/var/lib/openotter ghcr.io/wolfmarine2/openotter:0.2.0
unset OPENOTTER_ADMIN_PASSWORD
```

浏览器访问 [http://127.0.0.1:3000](http://127.0.0.1:3000)。正式使用前应保留数据卷，移除初始化密码后重建容器。升级现有实例请先阅读 [v0.2.0 迁移说明](docs/releases/v0.2.0.md)。

### Docker Compose

安装 Docker Engine 和 Compose v2，在仓库根目录执行以下命令。

```sh
cp -n .env.example .env
```

用编辑器在 `.env` 中设置 `OPENOTTER_ADMIN_PASSWORD`，并限制文件读取权限。然后启动服务。

```sh
chmod 600 .env
docker compose up -d --build
docker compose logs -f openotter
```

访问 [http://127.0.0.1:3000](http://127.0.0.1:3000)。数据保存在 Compose 的 `data` 卷中。确认能登录后，清空 `.env` 内的初始密码并执行 `docker compose up -d`，已创建的账户不会被重置。

### Rust 源码

安装当前稳定版 Rust、Cargo 和 C 编译器。SQLite 随 Rust 依赖一起编译。服务端直接读取进程环境变量，以下示例使用 Bash。

```bash
git clone https://github.com/wolfmarine2/OpenOtter.git
cd OpenOtter
cargo build --locked -p openotter-server
read -rsp '设置初始管理员密码：' OPENOTTER_ADMIN_PASSWORD && echo
OPENOTTER_ADMIN_PASSWORD="$OPENOTTER_ADMIN_PASSWORD" ./target/debug/openotter-server
```

使用源码包时，直接在解压后的仓库根目录从 `cargo build` 开始。首次初始化之后，在同一目录下运行 `cargo run --locked -p openotter-server` 即可。数据库默认位于 `data/openotter.sqlite3`。

### 连接模型

所有模型设置留空时，服务端仅回显输入，便于检查客户端与账号流程。要获得 AI 回复，配置以下变量并重启。示例连接已运行的本机 Ollama，模型名须与本机实际安装的模型相符。

```bash
export OPENOTTER_BASE_URL=http://127.0.0.1:11434/v1
export OPENOTTER_MODEL=qwen3:8b
cargo run --locked -p openotter-server
```

远程服务使用 HTTPS，把供应商密钥放在服务端的 `OPENOTTER_API_KEY` 中。通过 `OPENOTTER_MODELS` 增加逗号分隔的可选模型。容器有独立的网络命名空间，容器内的回环地址指向容器自身。详见[部署说明](docs/deployment.md)。

## 开始使用

![工作区设置](docs/images/settings-v2.jpg)

1. 点击左下角头像进入「用户管理」，用超级管理员账号创建普通账号。普通账号可独立创建空间和助手。
2. 选择「创建示例团队」或创建自己的助手。在左侧点选助手进入私聊，使用「＋」创建多人群聊。点击消息旁的更多菜单可转发给另一位助手或保存为页面。
3. 点击聊天顶部的助手名切换详情面板。点击「电脑」导入资料并选择是否让模型读取。在「例行任务」里设定时间间隔，在「待办」里维护清单。
4. 点击头像进入「账号设置」。模型、记忆、时区和外观等设置按账户保存。组织邀请需要对方接受，成员身份不会授予读取他人聊天的权限。
5. 可从[预发布页](https://github.com/wolfmarine2/OpenOtter/releases/tag/v0.2.0)下载适配 Windows、macOS、Linux 的桌面和命令行客户端，也可以用 Cargo 启动。跨设备操作后，点击刷新或同步以获取最新数据。

| 客户端 | 入口 |
| --- | --- |
| Web / PWA | 浏览器访问部署根地址。在支持的浏览器菜单中选择安装或添加到主屏幕 |
| [桌面端](apps/desktop/README.md) | `cargo run --locked -p openotter-desktop` |
| [命令行](apps/cli/README.md) | `cargo run --locked -p openotter-cli -- -u admin` |

## 源码布局

```text
apps/
  server/          Axum API、SQLite 迁移、模型适配器和调度器
  web/             原生 HTML、CSS、JavaScript 模块、PWA 清单及图标
  desktop/         Rust / egui 原生桌面客户端
  cli/             Rust 交互终端与脚本入口
crates/protocol/   服务端与客户端共用的 Rust 数据类型
deploy/            服务端 Dockerfile
docs/              架构、API、部署和使用截图
tests/             HTTP 集成测试和浏览器测试
.github/           CI、Issue 与拉取请求模板
```

## 版本范围与许可

OpenOtter 参照 [Rakazo](https://github.com/elie222/rakazo) 的公开功能进行独立实现。当前版本面向单机自托管。群聊参与者为同一账号下的助手，记忆由用户维护。「电脑」提供文件管理和只读文件命令，不接入宿主机 Shell。转发需要用户操作。语音依赖浏览器，暂不支持持续双向通话。完整范围见[架构与取舍](docs/architecture.md)。

项目采用 [Apache License 2.0](LICENSE)。请参阅 [NOTICE](NOTICE)、[安全说明](SECURITY.md) 和 [更新记录](CHANGELOG.md)。
