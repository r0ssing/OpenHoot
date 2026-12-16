# Architecture

One Axum process serves HTTP, WebSockets and compiled Vite assets. React renders host/player screens, Motion animates transitions, and Tailwind plus app-owned CSS defines the visual identity. The supplied scientist owl is the mascot. No remote fonts, analytics or runtime external services are used.

## Ownership and state

The registry maps collision-checked, random six-digit PINs to bounded command senders. A Tokio task exclusively owns each session: quiz, players, scores, credentials, timers and connections. Commands are serialised through a 512-entry queue. Each socket has a 32-event control queue and a watch channel retaining only its latest snapshot, so simultaneous answers cannot cause a growing snapshot backlog. Socket writes time out after five seconds; disconnected clients recover through a fresh snapshot. A global semaphore limits sockets to 1000.

```text
Lobby --host start--> Reveal --3 seconds--> Answering
                                            |
                                 all answered / deadline
                                            v
                                         Results
                                            |
                                      host continue
                                            v
                                       Leaderboard
                                        /       \
                            next question       final question
                                  |                  |
                                Reveal             Podium
```

The host can end any phase. Inactivity, a six-hour lifetime or server shutdown also closes a session. Sessions are not persisted. Registry entries for finished sessions are removed on subsequent game creation; lookups reject closed handles.

Phase transitions increment a revision. Host start/continue commands must carry that revision, preventing accidental double progression. Questions use zero-based IDs; stale answers are rejected. Only one answer is accepted per player and question. Session credentials cannot control another game.

## Timing and scoring

Deadlines use Tokio monotonic `Instant`s. The actor checks them every 100 ms and before processing commands. The answer handler also checks its deadline, so delayed timer processing cannot admit late answers. The server processing time is authoritative; client timestamps are neither requested nor trusted.

Reveal lasts three seconds; the answering timer starts when the server opens that phase. A lagging server never consumes the question's answer window during reveal. All participants, including disconnected roster members, must answer to finish early; otherwise the deadline ends the question.

```text
correct: round(points × (0.5 + 0.5 × remaining_time / time_limit))
incorrect / unanswered: 0
```

Scores are applied once when answering ends. Ties use lower cumulative response time, then join order. Unanswered questions contribute the full time limit to cumulative response time.

Snapshots contain server wall time and projected wall-clock deadline for display only. The frontend measures elapsed display time using `performance.now()`. Ranking and scoring do not depend on browser clocks.

## Privacy, security and recovery

- Private quizzes are never serialised as public game state. `PublicQuestion` excludes answer keys. During reveal, choices are also withheld. Correct index/distribution/gained points are sent only after answering ends and cleared on the next reveal.
- Host and player credentials are independent UUIDv4 tokens; PINs are identifiers, not credentials. Welcome events expose a token only to its own connection.
- Recovery credentials live in per-tab `sessionStorage`, not query strings. One active socket per identity; replacing it closes the previous connection. Lost credentials cannot be recovered in this account-free MVP.
- Joining is lobby-only. Reconnecting is permitted throughout the game. Disconnecting does not delete players or stop the countdown. A missing host prevents manual progression, not timer expiry.
- WebSockets require an allowed browser Origin, a first authentication/join message within ten seconds, protocol v1 and messages no larger than 8 KiB. Ping/pong detects silent connections.
- Peer-IP limits: 20 create attempts and 600 WebSocket upgrades per minute; 30 client text commands per second per connection. Forwarded-IP headers are deliberately not trusted. When behind a proxy the limits aggregate at the proxy IP: add per-client abuse limits at ingress for public deployments.
- Quiz size, string lengths, game counts, player counts and connection counts are bounded. These controls are not a substitute for public-ingress DDoS protection.
- Structured logs exclude quiz bodies, nicknames and credentials. Do not enable body/header logging at ingress. TLS is required for public use. No public game-list endpoint exists.
- Browser security headers disallow framing and external scripts. HTTP API creation accepts JSON only; there are no cookie-based privileges.

## Testing and deployment

Paused-clock unit tests exercise deadlines, scoring and duplicate answers. Contract fixtures compare Rust validation with the formal schema. WebSocket integration tests exercise 40 concurrently answering participants, authorisation, reconnects and complete phase progression. Playwright tests exercise the real production frontend and mobile layout.

The OCI image contains only the release binary, built frontend, health-check client and base OS packages; it runs non-root with no persistent volumes. Deploy one replica behind WebSocket-capable HTTPS ingress. Rolling replacement destroys active games: schedule upgrades between games. SIGTERM marks readiness false and closes session sockets before Axum finishes draining.
