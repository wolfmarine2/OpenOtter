# OpenOtter 桌面客户端

桌面客户端使用 Rust、eframe 和 egui，直接通过 HTTP API 连接 [OpenOtter 服务端](../../README.md)。使用与 Web 端相同的账户即可访问助手、会话、任务和页面。客户端可连接本机实例或远程 HTTPS 实例。

## 启动

先按项目根目录的说明启动服务端。然后在项目根目录的另一终端运行以下命令。

```sh
cargo run --locked -p openotter-desktop
```

登录页默认连接 `http://127.0.0.1:3000`。可以直接修改地址，或在启动时指定默认值。

```sh
OPENOTTER_SERVER=https://otter.example.org cargo run --locked -p openotter-desktop
```

地址只填写协议、主机名和端口。只有回环地址和 `localhost` 可以使用 HTTP。远程访问要求服务器提供系统信任的 HTTPS 证书，客户端不会自动跟随重定向。

## 工作区

左侧按空间列出助手，可搜索并查看未读标记。消息支持引用、表情和转发。右侧查看助手信息、待办和例行任务。客户端内可调整个人资料、模型、密度和记忆。文件区、应用连接和部分高级设置在默认浏览器打开，Web 使用独立登录会话，链接不会携带客户端令牌。Markdown 和浏览器语音在 Web 端使用。

## 使用

1. 在「我的助手」中为助手设置名称、指令和可选的长期记忆。实例提供多个模型时，可在管理员配置的列表中选择。顶部显示「演示模式」时，服务端只会回显输入。
2. 点击「开始对话」，填写名称并选择 1 至 8 位助手。默认按选择顺序回复。输入 `@助手名 ` 并加上问题可指定回复人。按 Ctrl + Enter 发送，macOS 使用 Command + Enter。
3. 在「定时任务」中选择助手、填写指令和执行间隔。可以手动运行并查看记录。关闭客户端后，运行中的服务端仍会执行启用的任务。
4. 把助手回复或成功的任务结果存为页面，也可直接在「页面」中创建和编辑正文。开启分享后，持有链接的人可以免登录阅读当前内容和后续更新。需要撤销访问时，点击「关闭分享」。
5. 跨设备更新后，点击「同步工作区」拉取当前内容。客户端不保存离线副本，未发送的草稿只保留在当前登录会话。
6. 超级管理员可在「用户管理」中创建用户、修改其他用户的角色、启停账户、重置密码并查看审计记录。修改自己的密码或退出登录，请打开左下角「账户」。

客户端使用 `POST /api/token` 获取原生客户端会话，后续请求使用 Bearer 认证。令牌只保存在内存中。直接关闭窗口会丢弃本地会话。需要立即撤销服务端会话时，请先点击「退出登录」。模型密钥只在服务端配置。

## 环境与构建

需要可用的图形桌面、OpenGL 驱动和中文字体。Linux 支持 X11 和 Wayland。客户端会尝试使用系统中的微软雅黑、苹方、Noto Sans CJK 等字体。若登录页提示缺少字体，请安装中文字体，或通过 `OPENOTTER_FONT` 指定支持中文的 TTF、OTF 或 TTC 文件，然后重启。

```sh
OPENOTTER_FONT=/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc cargo run --locked -p openotter-desktop
cargo build --release --locked -p openotter-desktop
```

发布构建生成 `target/release/openotter-desktop`，Windows 下为 `openotter-desktop.exe`。构建时会嵌入 [Web 端的图标](../web/icon-192.png)。运行客户端无需另外启动浏览器或前端开发服务器。

## 测试

地址校验和 egui 离屏交互测试可在无显示器环境中执行。端到端测试需先构建服务端，然后用绝对路径指定该可执行文件。测试会在随机回环端口启动独立进程，使用内存数据库和演示模型，退出时关闭进程。

```sh
cargo test --locked -p openotter-desktop
cargo build --locked -p openotter-server
OPENOTTER_TEST_SERVER_BIN="$PWD/target/debug/openotter-server" cargo test --locked -p openotter-desktop -- --ignored
```
