# OpenHoot ✳

**Big brains. Bigger hoot.** A free, open-source live quiz laboratory, featuring a slightly eccentric scientist owl.

Host imports a JSON quiz → players join with a PIN or QR code → everyone answers live → celebrate the podium. No registration, subscriptions, database or external services.

## Run locally

Requires Rust 1.94.1+, Node.js 22+ and npm.

```sh
cargo test --workspace --locked
cd frontend
npm ci
npm run build
cd ..
cargo run --locked -p openhoot
```

Open **http://localhost:8080**. Choose **Host a game**, import a quiz or try the included giraffe quiz. Participants need a URL they can reach, not `localhost` on another device.

For frontend hot reload, run `cargo run -p openhoot` and, in a second terminal, `npm run dev` inside `frontend`. Open the Vite URL. Vite proxies HTTP and WebSocket traffic to Rust.

## Container

Run the published image (Docker or Podman; AMD64 and ARM64):

```sh
podman run --rm --name openhoot -p 127.0.0.1:8080:8080 \
  --read-only --cap-drop=all --security-opt=no-new-privileges \
  ghcr.io/r0ssing/openhoot:1.0.0
```

Or build from source:

```sh
podman build --format docker -f Containerfile -t localhost/openhoot:dev .
podman run --rm --name openhoot -p 127.0.0.1:8080:8080 \
  --read-only --cap-drop=all --security-opt=no-new-privileges \
  localhost/openhoot:dev
```

Docker supports the same `Containerfile` and run flags (omit `--format docker` when building with Docker). The Docker-compatible image format preserves embedded health-check metadata; Podman's default OCI format drops that metadata. Quadlet also defines its health check explicitly. For a public service, configure `PUBLIC_ORIGIN=https://your-hostname` and terminate TLS at your reverse proxy. The image runs as UID/GID 10001 and needs no writable volumes.

CI tests the app and publishes AMD64/ARM64 images to `ghcr.io/r0ssing/openhoot` on main/tag pushes. Deployment is always explicit; use a reviewed **image digest**, not a mutable tag. Nothing is deployed automatically.

See [deployment instructions](docs/deployment.md), including a rootless Podman/Quadlet template.

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `BIND_ADDR` | `0.0.0.0:8080` | HTTP/WebSocket listener |
| `PUBLIC_ORIGIN` | unset | Exact browser origin, without trailing slash; set behind HTTPS ingress |
| `FRONTEND_DIR` | `frontend/dist` | Compiled frontend; image sets `/app/frontend` |
| `RUST_LOG` | `openhoot=info,tower_http=info` | Structured logging filter |

Health: `/health/live` and `/health/ready`. SIGTERM/Ctrl-C close sessions and shut down gracefully.

## Test

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cd frontend
npm ci
npm run build
npx playwright install chromium
npm run test:e2e
```

Rust tests cover validation/schema agreement, game deadlines, duplicate/late answers, scoring, role separation, 40 concurrent WebSocket participants and identity recovery. Browser tests cover import errors, mobile play, host/player recovery, results, timeout feedback and final podiums.

Rust tests regenerate committed TypeScript protocol types under `frontend/src/generated`; CI checks for drift.

## Deliberately small

- Multiple-choice questions, one correct answer, 2–4 choices.
- Host-controlled progression, speed-based scoring and live rankings.
- Up to 100 questions, 200 participants per game and 100 active games per process. These are resource safeguards, not paid tiers or benchmarked capacity guarantees.
- Games are **in memory**. Restarting or replacing the container ends them. Use one replica; do not load-balance sessions across processes.
- New players join in the lobby; returning players can reconnect during play. Recovery credentials are stored per browser tab in `sessionStorage`; keep the same tab open. Clearing storage or closing the tab can lose the identity.
- Idle sessions expire after one hour, completed sessions after ten idle minutes, and all sessions after six hours.

Read the [quiz format](docs/quiz-format.md), [architecture](docs/architecture.md), [protocol](docs/protocol.md) and [future feature backlog](FEATURES.md).

MIT licensed. **Free to play. Free to host. Free to modify.**
