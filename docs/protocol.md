# WebSocket protocol v1

Endpoint: `/api/ws`, same origin as the browser frontend (`wss://` under HTTPS). UTF-8 JSON messages are discriminated by `type`. Fields use snake_case, except imported Quiz v1 fields, which use camelCase.

Canonical definitions: [`backend/src/protocol.rs`](../backend/src/protocol.rs). Generated TypeScript: [`frontend/src/generated`](../frontend/src/generated). Run `cargo test --workspace` to regenerate types; CI rejects drift. Client messages reject unknown fields.

## First message

Send exactly one of these within ten seconds:

```json
{"type":"join","version":1,"pin":"123456","nickname":"Professor Hoot"}
{"type":"authenticate","version":1,"pin":"123456","token":"HOST_TOKEN"}
{"type":"resume","version":1,"pin":"123456","token":"PLAYER_TOKEN"}
```

Nicknames are unique within the game (case-insensitive), trimmed, 1–24 characters without controls. Join only in lobby. `authenticate` is host-only; `resume` is player-only. Invalid credentials do not silently create a new player.

Success sends `welcome` with `version`, `pin`, private `token` and `role` (`host` or `player`), followed by an authoritative `snapshot`. Save the token before sending commands. Never put it in a URL or share a host token with participants.

## Commands

```json
{"type":"start","request_id":"unique-id","revision":0}
{"type":"answer","request_id":"unique-id","question_id":0,"answer":2}
{"type":"continue","request_id":"unique-id","revision":3}
{"type":"end","request_id":"unique-id"}
```

- `start`: host, lobby, at least one player.
- `answer`: player, current answering phase, current question ID, valid zero-based answer index, before deadline, no previously accepted answer.
- `continue`: host; results → leaderboard, leaderboard → next reveal or podium.
- `end`: host; closes the game for everyone.

Use the latest snapshot revision for `start`/`continue`. Request IDs correlate responses; they are **not** a durable idempotency cache. Phase guards and immutable answers prevent duplicate advancement/submission. After an uncertain connection failure, resume and inspect the snapshot rather than replaying pending commands blindly.

## Events

| Type | Payload |
| --- | --- |
| `welcome` | `version`, `pin`, `token`, `role` |
| `snapshot` | Full role-specific `state` |
| `ack` | `request_id`, command accepted |
| `error` | `request_id` (nullable), `code`, actionable `message` |
| `closed` | `reason`; terminal game expiry/end/shutdown |

Connection-level errors have null request IDs and are terminal. Command errors preserve the connection. Network closes without `closed` may be retried with exponential backoff and jitter; authentication still may fail if the game expired or server restarted.

Snapshots include phase/revision, quiz title, question count, current public question, standings, host connectivity, answer count, server time and optional deadline. They include no credentials. `personal` is null for hosts and contains only the recipient's identity, selection, score, rank and optional gained points for players.

`correct_answer`, `distribution` and `personal.gained` are null until results. They remain visible through leaderboard/podium, then clear before the next question. Reveal snapshots contain question text but no choices. Numeric times are Unix milliseconds; the server's monotonic clock remains authoritative.

`revision` changes on phase transitions, not every presence/answer update. Events are ordered on each connection. A snapshot supersedes all previous snapshots, including on reconnect. An ACK alone is not the next game state.

## HTTP support

`POST /api/games`: Quiz v1 JSON body. On success: HTTP 201 `{"pin":"123456","token":"HOST_TOKEN"}`. Invalid JSON/fields return 4xx with `{"error":"..."}`. Capacity/rate/shutdown failures return 429/503. Health endpoints: `/health/live`, `/health/ready`.
