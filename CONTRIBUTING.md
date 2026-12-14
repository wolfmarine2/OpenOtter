# 参与 OpenOtter

欢迎提交 Bug 报告、文档修订和功能 PR。讨论新功能时，请描述要解决的具体场景、涉及哪些客户端，以及对已有账号和数据的影响。提交前请阅读[行为准则](CODE_OF_CONDUCT.md)与[安全说明](SECURITY.md)。

## 准备工作

1. 安装稳定版 Rust、Cargo、C 编译器和 Python 3。桌面端还需要图形环境与中文字体，详见[桌面端说明](apps/desktop/README.md)。
2. 参照[快速开始](README.md)启动开发实例。使用独立的开发数据库，模型设置留空即可本地验证账号和数据流程。
3. 在独立分支实现修改。Web 端是浏览器原生模块，更改后重新构建服务端。修改响应类型时同步检查 `crates/protocol`、Web、桌面、CLI 和 [API 文档](docs/api.md)。
4. 新的 SQLite 迁移添加到 `apps/server/migrations`，按顺序登记到 `db.rs`。保留已发布的迁移文件。数据库变更请描述备份和回退步骤。

## 检查

在仓库根目录运行以下命令。HTTP 和桌面联调会启动独立的本机进程，使用临时数据，不需要模型密钥。

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
OPENOTTER_TEST_SERVER_BIN="$PWD/target/debug/openotter-server" cargo test --locked -p openotter-desktop -- --ignored
python3 -B -m unittest discover -s tests -v
```

浏览器测试使用 Playwright Python。可在虚拟环境中安装，已有 Chromium 时可设置 `CHROMIUM_BIN` 指向可执行文件，跳过浏览器下载。

```sh
python3 -m pip install playwright
python3 -m playwright install chromium
python3 -B tests/web_smoke.py
```

修改容器配置时，至少运行 `docker compose --env-file .env.example config --quiet`，再用空数据卷启动并确认健康检查通过。测试用户、临时密码和演示内容不应进入发布环境。

## 提交

- 提交主题聚焦一项变更，说明原因和验证方法。界面变更请附不含私人信息的截图。
- 修改依赖后保留更新的 `Cargo.lock`，声明新引入的第三方素材来源与许可。
- 请勿提交数据库、私密配置、真实 API 密钥、会话令牌、分享链接或构建产物。
- 贡献者应拥有提交内容的授权。提交到本项目的贡献按 [Apache-2.0](LICENSE) 提供。
