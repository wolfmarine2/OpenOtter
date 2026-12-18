# HTTP API

[返回首页](../README.md) · [Rust 响应类型](../crates/protocol/src/lib.rs)

请求发往实例根地址下的 `/api`，下表省略该前缀。ID 为整数，时间为 UTC Unix 秒。POST、PUT、PATCH 使用 `Content-Type: application/json`，无参数时发送 `{}`。响应直接为 JSON 对象或数组。失败响应形如 `{"error":"请重新登录"}`。

## 认证与管理

| 方法与路径 | 请求 | 返回 |
| --- | --- | --- |
| GET /health | 公开 | `{"ok":true}` |
| POST /login | `username, password` | `{user, token:null}` 和 HttpOnly Cookie |
| POST /token | `username, password` | `{user, token}`，原生客户端使用 |
| GET /me | 当前会话 | User |
| GET /info | 当前会话 | `{provider, model, demo, models}` |
| POST /logout | `{}` | 撤销当前会话 |
| POST /password | `current_password, password` | 更改本人密码并注销全部设备 |
| GET /admin/users | 超级管理员 | User 数组 |
| POST /admin/users | `username, password, role` | User |
| PATCH /admin/users/{id} | 至少提供 `enabled`、`role`、`password` 之一 | User |
| GET /admin/audit | 超级管理员 | 最近 200 条 Audit，含操作者、动作、目标和时间 |

`User` 含 `id, username, role, enabled, created_at`。账号名为 3 至 48 个英文字母、数字、点、下划线或短横线，忽略 ASCII 大小写。密码为 12 至 256 个字符，不能全为空白。角色取值为 `superadmin` 或 `user`。管理员不能停用自己或移除自己的管理权限，本人改密必须提供当前密码。变更角色、停用账号或重置密码均会撤销该用户的所有会话。

浏览器从同源站点调用 API。原生客户端通过 `Authorization: Bearer <token>` 发送令牌。会话有效期为 7 天，每个账号最多 20 个会话，超过后淘汰最早的会话。请勿在 URL 中携带令牌。

## 工作区资源

下列四个集合支持 `GET /集合` 列出、`POST /集合` 新建、`PUT /集合/{id}` 整体替换、`DELETE /集合/{id}` 删除。创建和更新返回资源对象，删除返回 `{"ok":true}`。每个对象均带 `id`。

| 集合 | 写入字段 | 其他返回字段 |
| --- | --- | --- |
| bots | `name, instructions, memory?, model?` | `created_at` |
| chats | `title, bot_ids` | `updated_at` |
| routines | `name, bot_id, prompt, interval_minutes, enabled` | `next_run` |
| pages | `title, content` | `updated_at, share_id` |

- 助手名最多 40 字符，在当前账号内唯一，不能包含空白或 @。指令和记忆各限 8,000 字符。空模型名表示跟随实例默认值。仍被会话或任务使用的助手不能删除。
- 会话标题、页面标题和任务名称最多 100 字符。会话需要 1 至 8 个不重复的本人助手 ID。删除会话会删除历史消息。
- 任务提示词最多 8,000 字符，间隔为 1 至 525,600 分钟。删除任务会删除运行记录。
- 页面正文最多 100,000 字符。默认私有，`share_id` 为空值。链接只在主动开启分享后生成。

| 方法与路径 | 请求与结果 |
| --- | --- |
| GET /chats/{id}/messages | 全部消息，按 ID 升序 |
| POST /chats/{id}/messages | `{"content":"@编辑 请复核"}`，最多 12,000 字符。仅返回本轮用户和助手消息 |
| POST /routines/{id}/run | `{}`，等待本次执行结束，返回 Run |
| GET /routines/{id}/runs | 最近 100 次执行，最新在前 |
| PUT /pages/{id}/share | `{"shared":true}` 开启，`false` 撤销。返回 Page |
| GET /shared/{share_id} | 无需登录，返回公开页面。浏览器阅读路径为 `/share/{share_id}`，没有 `/api` 前缀 |

`Message` 含 `id, role, author, content, created_at, reply_to, forwarded_to, reaction`。角色为 `user` 或 `assistant`。`Run` 含 `id, routine_id, status, output, created_at`。创建运行记录成功时，模型调用失败仍会返回 HTTP 200 和 `status: "error"`。其余状态为 `running` 和 `success`。

## 工作区

以下接口均需登录。只有资源所有者可读写。POST 创建和 PUT 更新空间、文件或待办时返回保存后的记录，DELETE 删除返回 `{"ok":true}`。

| 方法与路径 | 请求与结果 |
| --- | --- |
| GET /workspace | 返回 spaces、todos、summaries 与最近 50 次任务 activity。每条会话摘要含 id、preview、last_id、unread |
| GET, POST /spaces · PUT, DELETE /spaces/{id} | 写入 name、color。颜色为 blue、purple、orange、green、pink 或 teal。删除空间只解除分组 |
| PUT /bots/{id}/space | 传 space_id 或 null |
| GET, POST /todos · PUT, DELETE /todos/{id} | 写入 bot_id、title（最多 200 字）、details（最多 8000 字）、done |
| GET, POST /bots/{id}/files · PUT, DELETE /bots/{id}/files/{file_id} | name、content、pinned。每个助手 20 个 UTF-8 文本，单个 64 KiB，模型可读的文件合计 32 KiB |
| POST /chats/{id}/read | last_id 是当前会话已读的最后一条消息 ID，0 重置为未读 |
| GET /search?q= | 最近 50 个匹配项，含 id、chat_id、author、content 摘要、created_at |
| POST /chats/{id}/messages | 另可传 reply_to 引用同会话消息，引用最多 4000 字 |
| PUT /messages/{id}/reaction | reaction 最多 12 字，空字符串移除 |
| POST /messages/{id}/forward | 传 bot_id。目标私聊执行成功后写入转发回执，返回 chat_id、bot_id。内容最多 12000 字 |
| GET, PATCH /settings | 读取或部分更新个人设置，包括 model、memory、theme、language、timezone、voice、notifications、experimental。version 只读 |
| GET /devices · PATCH, DELETE /devices/{id} | 列出设备、用 name 命名、撤销其他会话。当前会话使用 /logout |
| GET, POST /organization · PATCH, DELETE /organization/{id} | 列出、用 name 创建和重命名、解散组织 |
| POST /organization/{id}/members · POST /organization/{id}/accept | 用 username 邀请已注册用户，受邀用户发送空对象接受 |
| DELETE /organization/{id}/members/{user_id} | 移除成员或退出 |
| GET /usage · GET /updates | 保留数据的使用统计，或请求 GitHub 检查发布版本。统计不代表供应商计费 |

应用、保管库与审批接口参见[连接应用](integrations.md)。

## Python 调用示例

示例从终端读取密码，使用本机演示服务，列出当前账号的助手，最后撤销本次会话。

```python
import getpass
import json
from urllib.request import Request, urlopen

base = "http://127.0.0.1:3000/api"
headers = {"Content-Type": "application/json"}

def call(path, data=None):
    body = json.dumps(data).encode() if data is not None else None
    with urlopen(Request(base + path, data=body, headers=headers), timeout=30) as response:
        return json.load(response)

session = call("/token", {"username": input("用户名 "), "password": getpass.getpass()})
headers["Authorization"] = "Bearer " + session["token"]
try:
    for bot in call("/bots"):
        print(bot["id"], bot["name"])
finally:
    call("/logout", {})
```

## 常见错误

| 状态码 | 含义 |
| --- | --- |
| 400 / 415 / 422 | 参数错误、请求媒体类型不支持或 JSON 结构不符 |
| 401 / 403 | 登录失效、权限不足或跨站写入 |
| 404 | 资源不存在、归属其他账号或分享已撤销 |
| 409 | 并发修改、名称冲突、任务正在运行或助手仍被引用 |
| 429 | 登录频率或并发数超过限制 |
| 502 | 模型服务超时、拒绝请求或返回无法读取的内容 |
