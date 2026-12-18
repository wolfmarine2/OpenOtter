# 自托管、升级与备份

[快速开始](../README.md) · [架构](architecture.md) · [安全说明](../SECURITY.md)

## 配置

服务端读取进程环境变量。Compose 从项目根目录的 `.env` 读取并传入模型、管理员和 Cookie 配置。直接运行 Rust 二进制文件时请在进程管理器或终端中设置这些变量。

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| OPENOTTER_ADMIN_USERNAME | `admin` | 空数据库首个超级管理员 |
| OPENOTTER_ADMIN_PASSWORD | 空 | 首次启动必填，12 至 256 字符。已初始化时忽略 |
| OPENOTTER_BIND | `127.0.0.1:3000` | 进程监听地址。容器内为 `0.0.0.0:3000`，Compose 只映射宿主机回环端口 |
| OPENOTTER_DB | `data/openotter.sqlite3` | SQLite 文件。容器中为 `/var/lib/openotter/openotter.sqlite3` |
| OPENOTTER_SECURE_COOKIES | `false` | 使用 HTTPS 时设为 `true` |
| OPENOTTER_BASE_URL | 空 | OpenAI 兼容 API 根地址，通常以 `/v1` 结束 |
| OPENOTTER_MODEL | 空 | 默认模型 ID |
| OPENOTTER_MODELS | 空 | 同一服务的其他允许模型，英文逗号分隔 |
| OPENOTTER_API_KEY | 空 | 可选 Bearer 密钥，仅由服务端使用 |
| OPENOTTER_VAULT_KEY | 空 | 64 位十六进制密钥，用 `openssl rand -hex 32` 生成，单独保管和备份 |
| OPENOTTER_WEBHOOK_URLS | 空 | 允许的完整 HTTPS 地址，英文逗号分隔。详见[应用连接](integrations.md) |
| OPENOTTER_SERVER | `http://127.0.0.1:3000` | 桌面与命令行客户端连接的服务器根地址 |

首次启动后移除初始化密码。推荐使用单独的日常账号，并为应急恢复保留另一个受信任的超级管理员。现有账户的密码只能从个人设置或由其他管理员重置。重新设置初始化变量不会覆盖账户。

## 从 0.1.0 升级

先按下文备份数据库，停止所有旧进程，再将镜像改为 `ghcr.io/wolfmarine2/openotter:0.2.0` 并沿用原卷。首次启动会在一个事务中执行迁移 004–006。检查能否登录、打开旧聊天和查阅旧任务。降级前须还原升级前的备份，切勿手动改写 `PRAGMA user_version`。启用保管库时，丢失密钥会导致凭据无法恢复。

## 模型接入

先验证演示模式下能完成登录、创建助手、发消息和运行任务。然后为服务配置 `OPENOTTER_BASE_URL` 和 `OPENOTTER_MODEL`。服务端会自动追加 `/chat/completions`，使用非流式请求，读取 `choices[0].message.content`。

- 外部模型示例为 `OPENOTTER_BASE_URL=https://api.openai.com/v1`。设置供应商授权的模型名并从密钥管理器注入密钥。在供应商控制台设置用量与费用上限，多个用户和任务共享该额度。
- 本机模型可用 `http://127.0.0.1:11434/v1`。HTTP 仅限 `localhost`、`127.0.0.1` 和 `[::1]`。在 Docker 内访问宿主机模型时，使用受信任的 HTTPS 反向代理，或将 OpenOtter 直接部署在本机。
- 同一实例只能配置一个模型网关。设置 `OPENOTTER_MODELS` 后，助手编辑器可以按名称选择模型。删除某个模型后，使用它的助手需要重新选择。
- 任何模型环境变量非空时，服务会校验必需配置。部分配置会阻止启动。配置全部留空才启用演示模式。

## 运行和检查

Compose 需要支持 BuildKit 的 Docker 环境。复制并编辑配置后，在仓库根目录运行以下命令。

```sh
docker compose config --quiet
docker compose up -d --build
docker compose ps
curl -fsS http://127.0.0.1:3000/api/health
```

预期响应为 `{"ok":true}`，只说明 HTTP 进程可达。登录并实际发送一条消息来验证模型。容器以 UID 10001 运行。挂载自定义数据目录时需确保该用户可读写目录和数据库文件。

单机直接发布可执行 `cargo build --release --locked -p openotter-server`，复制 `target/release/openotter-server`、`LICENSE` 和 `NOTICE` 到目标主机。以专用低权限用户运行，使用绝对数据库路径和限制访问的目录。保持服务进程常驻以执行任务。

## HTTPS

生产环境使用专用域名，将根路径代理到服务端，并在 OpenOtter 中设置 `OPENOTTER_SECURE_COOKIES=true`。以下 Caddyfile 示例假设 Caddy 在同一主机上运行。将示例域名换成自己的域名并配置 DNS。

```caddyfile
otter.example.org {
    reverse_proxy 127.0.0.1:3000
}
```

确保反向代理的超时足以覆盖顺序群聊，单个模型请求上限 90 秒。不要公开数据库目录、Compose 配置或进程环境。访问日志应隐藏分享链接。用 HTTPS 地址登录桌面和命令行客户端，链接需使用系统信任的证书。PWA 安装通常需要 HTTPS 或本机访问。

## 备份与恢复

SQLite 采用 WAL 模式。不要在运行期间直接复制主文件作为完整备份。裸机可用 SQLite 自带的在线备份命令，示例针对默认路径。

```sh
umask 077
mkdir -p backups
sqlite3 data/openotter.sqlite3 ".backup 'backups/openotter-$(date +%Y%m%d-%H%M%S).sqlite3'"
```

Compose 可先停服，完整复制数据目录，再重新启动。备份包含账户信息、对话、记忆、任务、会话摘要和分享标识，应加密并限制读取。

```sh
umask 077
dest="backups/$(date +%Y%m%d-%H%M%S)"
mkdir -p "$dest"
docker compose stop openotter
docker compose cp openotter:/var/lib/openotter/. "$dest/"
docker compose start openotter
```

恢复时保留原数据，先用备份在新的空目录或新卷中验证。复制完整目录时保留配套的 WAL 文件。可用 `sqlite3 <备份文件> 'PRAGMA integrity_check;'` 检查，预期输出 `ok`。还原到较早时间点可能恢复当时的有效会话和分享链接，切换前检查账户、链接和任务。

## 升级

1. 记录当前提交或版本，并创建可还原备份。
2. 在新版本目录中构建，保留原有数据卷和环境配置。使用 Compose 时保持原项目名以复用数据卷。
3. 停止旧进程，再用新版本启动同一数据库。首次打开会在事务中执行未应用的迁移。
4. 验证健康检查、登录、历史记录和模型调用，再恢复对外访问。若必须回退，在新目录中用旧程序和升级前的备份一起恢复。

不要同时运行多个副本共享同一个 SQLite 文件。避免执行 `docker compose down -v`，该选项会删除数据卷。
