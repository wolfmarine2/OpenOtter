# OpenOtter

[简体中文](README.md) · [Architecture](docs/architecture.md) · [API](docs/api.md) · [Deployment](docs/deployment.md)

OpenOtter is a self-hosted AI workspace inspired by [Rakazo](https://github.com/elie222/rakazo). A Rust service embeds a Simplified Chinese Web app and serves a native Rust desktop client and CLI. Each account has its own assistants, chats, scheduled jobs and shareable text pages.

![OpenOtter workspace](docs/images/workspace.png)

## Run locally

Install stable Rust and a C compiler. In Bash, run these commands from the project root.

```bash
cargo build --locked -p openotter-server
read -rsp 'Choose an initial admin password (12–256 characters): ' OPENOTTER_ADMIN_PASSWORD && echo
OPENOTTER_ADMIN_PASSWORD="$OPENOTTER_ADMIN_PASSWORD" ./target/debug/openotter-server
```

Open [http://127.0.0.1:3000](http://127.0.0.1:3000) and sign in as `admin`. Create users under **用户管理**. The initial password is only used on an empty database. For later starts use `cargo run --locked -p openotter-server`. For Docker Compose, copy `.env.example` to `.env`, set the initial password and run `docker compose up -d --build`.

With model settings empty, the server echoes messages for local testing. Set `OPENOTTER_BASE_URL` to a compatible API base such as `https://api.openai.com/v1`, `OPENOTTER_MODEL` to a model available to your account and `OPENOTTER_API_KEY` to a server-side key, then restart. Remote connections require HTTPS. Configure a reverse proxy, enable secure cookies and review the [security notes](SECURITY.md) before exposing the service.

In another terminal, run `cargo run --locked -p openotter-desktop` or `cargo run --locked -p openotter-cli -- -u admin`. Clients read `OPENOTTER_SERVER`. The desktop client needs a Chinese font. The Web app can be installed as a PWA on supported devices.

This version supports explicit assistant memory, ordered group replies with @mentions, recurring prompts, revocable page links and account administration. See [scope](docs/architecture.md) for differences from Rakazo, including remote computers, external tools and native mobile apps.

Licensed under [Apache-2.0](LICENSE). See [NOTICE](NOTICE) and [Contributing](CONTRIBUTING.md).
