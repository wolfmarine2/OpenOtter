# 连接应用、保管库与审批

在聊天工作区左下角打开「连接应用」。使用 GitHub 公开仓库查询无需额外配置，服务端需要能访问 `api.github.com`。输入 `owner/repository` 即可查询仓库名称、说明、星标、语言、默认分支和更新时间。选择「保存为页面」会在当前用户的私有页面中生成一份快照。该查询不会使用保管库凭据，受 GitHub 匿名 API 额度限制。

## 配置 Webhook

1. 仅将信任的接收服务加入 `OPENOTTER_WEBHOOK_URLS`。用英文逗号分隔完整 HTTPS 地址，不能含用户名、密码或 URL 片段。未配置时关闭发送功能。仅服务端配置可以指定地址。
2. 接收服务需要 Bearer Token 时，运行 `openssl rand -hex 32` 生成 64 位十六进制密钥，存入 `OPENOTTER_VAULT_KEY`。使用密钥管理系统或受保护的部署环境变量，勿提交到仓库。将密钥和数据库分开备份。换钥前先删除原有凭据并准备重新录入。
3. 重启服务。在「设置 → 保管库」填写名称、接收地址和令牌。列表仅展示元数据。凭据使用 AES-256-GCM 加密，每条记录使用新的随机 nonce，并绑定用户、地址和名称。丢失密钥后无法恢复凭据。删除凭据会阻止引用它的待审批请求发出。
4. 在「连接应用 → Webhook」选择地址和凭据，填写标题及正文，提交审批。在「设置 → 审批」核对接收地址标识和消息内容，选择拒绝或批准。每个用户处理自己的请求，模型没有发送和审批权限。
5. 批准后服务端向配置地址发送 JSON 格式的 HTTPS POST 请求。选择凭据时附加 `Authorization: Bearer <token>`。超时为 15 秒，禁用重定向。2xx 响应视为成功。系统不保存接收服务返回的正文。

```json
{"title":"周报","text":"本周已完成回归测试。"}
```

每位已登录用户都能选择配置列表中的地址。若地址本身含有可直接发信的密钥，请确认接收端对所有用户开放。界面展示主机名和地址摘要前八位，便于区分同一主机上的不同服务。用户令牌、模型密钥和 Webhook 地址都不应出现在消息正文中。审批历史会保留标题和正文，默认展示最近 100 条记录并优先列出待审批请求。网络中断时，即使显示失败，接收端也可能已经处理了请求。若服务在发送过程中重启，记录可能停留在「发送中」。系统不会自动重发，请先在接收端确认结果。

## HTTP 接口

所有接口要求登录，写入请求使用 JSON。地址参数 `target` 均取自 `GET /api/integrations` 的 `targets[].id`，不会接受浏览器提交的 URL。

| 方法 | 路径 | 输入或结果 |
| --- | --- | --- |
| GET | `/api/integrations` | 返回 `targets` 和 `vault_ready` |
| POST | `/api/integrations/github` | 提交 `repository` 查询公开仓库 |
| GET | `/api/vault` | 列出当前用户的凭据元数据 |
| POST | `/api/vault` | 提交 `name`、`target`、`token` |
| DELETE | `/api/vault/{id}` | 删除凭据 |
| GET | `/api/approvals` | 查询审批记录 |
| POST | `/api/approvals` | 提交 `target`、可选 `secret_id`、`title` 和 `input` |
| POST | `/api/approvals/{id}/approve` | 以 `{}` 批准并发送已保存的消息 |
| POST | `/api/approvals/{id}/reject` | 以 `{}` 拒绝待审批请求 |
