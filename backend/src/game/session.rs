use crate::{
    protocol::*,
    quiz::{Quiz, text},
};
use std::{
    collections::HashMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::Instant,
};
use uuid::Uuid;

pub enum Identity {
    Host(String),
    Join(String),
    Resume(String),
}
pub enum Command {
    Connect {
        connection: Uuid,
        identity: Identity,
        output: mpsc::Sender<ServerMessage>,
        snapshots: watch::Sender<Option<Snapshot>>,
        reply: oneshot::Sender<Result<(), String>>,
    },
    Message {
        connection: Uuid,
        message: ClientMessage,
    },
    Disconnect(Uuid),
    Shutdown,
}

struct Peer {
    player: Option<usize>,
    output: mpsc::Sender<ServerMessage>,
    snapshots: watch::Sender<Option<Snapshot>>,
}
struct Answer {
    choice: usize,
    elapsed_ms: u64,
}
struct Player {
    id: String,
    token: String,
    nickname: String,
    score: u32,
    total_time: u64,
    answer: Option<Answer>,
    gained: u32,
}

pub struct Session {
    pin: String,
    host_token: String,
    quiz: Quiz,
    phase: Phase,
    revision: u32,
    question: usize,
    deadline: Option<Instant>,
    opened: Option<Instant>,
    players: Vec<Player>,
    peers: HashMap<Uuid, Peer>,
    last_activity: Instant,
    created: Instant,
}

impl Session {
    pub fn new(pin: String, host_token: String, quiz: Quiz) -> Self {
        Self {
            pin,
            host_token,
            quiz,
            phase: Phase::Lobby,
            revision: 0,
            question: 0,
            deadline: None,
            opened: None,
            players: vec![],
            peers: HashMap::new(),
            last_activity: Instant::now(),
            created: Instant::now(),
        }
    }

    pub async fn run(mut self, mut input: mpsc::Receiver<Command>) {
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        loop {
            tokio::select! {
                _ = tick.tick() => {
                    if self.advance_time() { self.broadcast(); }
                    let idle = if self.phase == Phase::Podium { 600 } else { 3600 };
                    if self.last_activity.elapsed() > Duration::from_secs(idle)
                        || self.created.elapsed() > Duration::from_secs(6 * 3600) { break; }
                }
                command = input.recv() => match command {
                    Some(Command::Connect { connection, identity, output, snapshots, reply }) => {
                        let result = self.connect(connection, identity, output, snapshots);
                        let ok = result.is_ok();
                        let _ = reply.send(result);
                        if ok { self.last_activity = Instant::now(); self.broadcast(); }
                    }
                    Some(Command::Message { connection, message }) => {
                        // Process expired deadlines before any queued command.
                        let timed = self.advance_time();
                        let changed = self.peers.contains_key(&connection) && self.handle(connection, message);
                        if timed || changed { self.broadcast(); }
                    }
                    Some(Command::Disconnect(id)) => {
                        self.peers.remove(&id);
                        self.broadcast();
                    }
                    Some(Command::Shutdown) | None => break,
                }
            }
            if self.phase == Phase::Closed {
                break;
            }
        }
        for peer in self.peers.values() {
            let _ = peer.output.try_send(ServerMessage::Closed {
                reason: "This game has ended or expired.".into(),
            });
        }
        tracing::info!(pin = %self.pin, "game closed");
    }

    fn connect(
        &mut self,
        id: Uuid,
        identity: Identity,
        output: mpsc::Sender<ServerMessage>,
        snapshots: watch::Sender<Option<Snapshot>>,
    ) -> Result<(), String> {
        let player = match identity {
            Identity::Host(token) if token == self.host_token => None,
            Identity::Host(_) => return Err("Invalid host credentials.".into()),
            Identity::Resume(token) => Some(
                self.players
                    .iter()
                    .position(|p| p.token == token)
                    .ok_or("Your player session could not be recovered.")?,
            ),
            Identity::Join(nickname) => {
                if self.phase != Phase::Lobby {
                    return Err(
                        "This game has already started. Only returning players can reconnect."
                            .into(),
                    );
                }
                if self.players.len() >= 200 {
                    return Err("This game is full (200 players).".into());
                }
                let nickname = nickname.trim().to_string();
                text(&nickname, 24, "Nickname")?;
                if self
                    .players
                    .iter()
                    .any(|p| p.nickname.to_lowercase() == nickname.to_lowercase())
                {
                    return Err("That nickname is already taken. Try another.".into());
                }
                let index = self.players.len();
                self.players.push(Player {
                    id: Uuid::new_v4().to_string(),
                    token: Uuid::new_v4().to_string(),
                    nickname,
                    score: 0,
                    total_time: 0,
                    answer: None,
                    gained: 0,
                });
                Some(index)
            }
        };
        // One active connection per identity. Dropping the old sender closes that socket.
        self.peers.retain(|_, peer| peer.player != player);
        let token = player
            .map(|i| self.players[i].token.clone())
            .unwrap_or(self.host_token.clone());
        output
            .try_send(ServerMessage::Welcome {
                version: PROTOCOL_VERSION,
                pin: self.pin.clone(),
                token,
                role: if player.is_some() { "player" } else { "host" }.into(),
            })
            .map_err(|_| "Connection closed.")?;
        self.peers.insert(
            id,
            Peer {
                player,
                output,
                snapshots,
            },
        );
        Ok(())
    }

    fn handle(&mut self, id: Uuid, message: ClientMessage) -> bool {
        let player = self.peers[&id].player;
        let (request, result) = match message {
            ClientMessage::Start {
                request_id,
                revision,
            } => {
                let result = if player.is_some() {
                    Err("Only the host can start the game.")
                } else if revision != self.revision || self.phase != Phase::Lobby {
                    Err("The game has moved on. Try again.")
                } else if self.players.is_empty() {
                    Err("Wait for at least one player to join.")
                } else {
                    self.reveal();
                    Ok(())
                };
                (request_id, result)
            }
            ClientMessage::Continue {
                request_id,
                revision,
            } => {
                let result = if player.is_some() {
                    Err("Only the host can continue.")
                } else if revision != self.revision {
                    Err("The game has moved on. Try again.")
                } else if self.phase == Phase::Results {
                    self.transition(Phase::Leaderboard, None);
                    Ok(())
                } else if self.phase == Phase::Leaderboard {
                    if self.question + 1 == self.quiz.questions.len() {
                        self.transition(Phase::Podium, None);
                    } else {
                        self.question += 1;
                        self.reveal();
                    }
                    Ok(())
                } else {
                    Err("Cannot continue during this phase.")
                };
                (request_id, result)
            }
            ClientMessage::Answer {
                request_id,
                question_id,
                answer,
            } => {
                let result = self.answer(player, question_id, answer);
                (request_id, result)
            }
            ClientMessage::End { request_id } => {
                let result = if player.is_some() {
                    Err("Only the host can end the game.")
                } else {
                    self.transition(Phase::Closed, None);
                    Ok(())
                };
                (request_id, result)
            }
            _ => (String::new(), Err("Authenticate only once per connection.")),
        };
        let changed = result.is_ok();
        let response = match result {
            Ok(()) => {
                self.last_activity = Instant::now();
                ServerMessage::Ack {
                    request_id: request,
                }
            }
            Err(message) => ServerMessage::Error {
                request_id: Some(request),
                code: "invalid_command".into(),
                message: message.into(),
            },
        };
        if self
            .peers
            .get(&id)
            .is_some_and(|peer| peer.output.try_send(response).is_err())
        {
            self.peers.remove(&id);
            return true;
        }
        changed
    }

    fn answer(
        &mut self,
        player: Option<usize>,
        question_id: u32,
        choice: usize,
    ) -> Result<(), &'static str> {
        let index = player.ok_or("Hosts cannot submit answers.")?;
        if self.phase != Phase::Answering || question_id != self.question as u32 {
            return Err("This question is not accepting answers.");
        }
        if self.deadline.is_none_or(|d| Instant::now() >= d) {
            return Err("Time is up.");
        }
        if choice >= self.quiz.questions[self.question].answers.len() {
            return Err("Invalid answer choice.");
        }
        if self.players[index].answer.is_some() {
            return Err("Your answer is already locked in.");
        }
        self.players[index].answer = Some(Answer {
            choice,
            elapsed_ms: self.opened.unwrap().elapsed().as_millis() as u64,
        });
        if self.players.iter().all(|p| p.answer.is_some()) {
            self.finish_question();
        }
        Ok(())
    }

    fn transition(&mut self, phase: Phase, after: Option<Duration>) {
        self.phase = phase;
        self.revision += 1;
        self.deadline = after.map(|d| Instant::now() + d);
    }

    fn reveal(&mut self) {
        for p in &mut self.players {
            p.answer = None;
            p.gained = 0;
        }
        self.opened = None;
        self.transition(Phase::Reveal, Some(Duration::from_secs(3)));
    }

    fn advance_time(&mut self) -> bool {
        if self.deadline.is_some_and(|d| Instant::now() >= d) {
            if self.phase == Phase::Reveal {
                self.opened = Some(Instant::now());
                self.transition(
                    Phase::Answering,
                    Some(Duration::from_secs(
                        self.quiz.questions[self.question].time_limit as u64,
                    )),
                );
                return true;
            }
            if self.phase == Phase::Answering {
                self.finish_question();
                return true;
            }
        }
        false
    }

    fn finish_question(&mut self) {
        let q = &self.quiz.questions[self.question];
        for p in &mut self.players {
            p.gained = p
                .answer
                .as_ref()
                .filter(|a| a.choice == q.correct_answer)
                .map(|a| super::score(q.points, a.elapsed_ms, q.time_limit as u64 * 1000))
                .unwrap_or(0);
            p.score += p.gained;
            // Unanswered questions use the full time limit for tie-breaking.
            p.total_time += p
                .answer
                .as_ref()
                .map(|a| a.elapsed_ms)
                .unwrap_or(q.time_limit as u64 * 1000);
        }
        self.transition(Phase::Results, None);
    }

    fn snapshot(&self, player: Option<usize>) -> Snapshot {
        let mut order: Vec<usize> = (0..self.players.len()).collect();
        order.sort_by_key(|&i| {
            (
                std::cmp::Reverse(self.players[i].score),
                self.players[i].total_time,
                i,
            )
        });
        let standings: Vec<Standing> = order
            .iter()
            .enumerate()
            .map(|(rank, &i)| Standing {
                id: self.players[i].id.clone(),
                nickname: self.players[i].nickname.clone(),
                score: self.players[i].score,
                rank: rank as u32 + 1,
                connected: self.peers.values().any(|p| p.player == Some(i)),
            })
            .collect();
        let visible = matches!(
            self.phase,
            Phase::Results | Phase::Leaderboard | Phase::Podium
        );
        let q = &self.quiz.questions[self.question];
        let mut distribution = vec![0; q.answers.len()];
        for p in &self.players {
            if let Some(a) = &p.answer {
                distribution[a.choice] += 1;
            }
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as f64;
        Snapshot {
            pin: self.pin.clone(),
            title: self.quiz.title.clone(),
            phase: self.phase,
            revision: self.revision,
            question_count: self.quiz.questions.len() as u32,
            question: (self.phase != Phase::Lobby).then(|| PublicQuestion {
                id: self.question as u32,
                text: q.question.clone(),
                answers: if self.phase == Phase::Reveal {
                    vec![]
                } else {
                    q.answers.clone()
                },
                time_limit: q.time_limit,
            }),
            host_connected: self.peers.values().any(|p| p.player.is_none()),
            answered_count: self.players.iter().filter(|p| p.answer.is_some()).count() as u32,
            correct_answer: visible.then_some(q.correct_answer),
            distribution: visible.then_some(distribution),
            personal: player.map(|i| self.personal(i, &standings)),
            standings,
            server_time: now,
            deadline: self
                .deadline
                .map(|d| now + d.saturating_duration_since(Instant::now()).as_millis() as f64),
        }
    }

    fn personal(&self, i: usize, standings: &[Standing]) -> Personal {
        Personal {
            id: self.players[i].id.clone(),
            answer: self.players[i].answer.as_ref().map(|a| a.choice),
            gained: matches!(
                self.phase,
                Phase::Results | Phase::Leaderboard | Phase::Podium
            )
            .then_some(self.players[i].gained),
            score: self.players[i].score,
            rank: standings
                .iter()
                .find(|s| s.id == self.players[i].id)
                .unwrap()
                .rank,
        }
    }

    fn broadcast(&mut self) {
        // Compute ranking/distribution once, then add only the recipient's private fields.
        let base = self.snapshot(None);
        let failed: Vec<_> = self
            .peers
            .iter()
            .filter_map(|(id, peer)| {
                let mut state = base.clone();
                state.personal = peer.player.map(|i| self.personal(i, &base.standings));
                peer.snapshots.send(Some(state)).err().map(|_| *id)
            })
            .collect();
        // Only the latest snapshot is retained; bursts never fill a socket's event queue.
        for id in failed {
            self.peers.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game() -> Session {
        Session::new(
            "123456".into(),
            "secret".into(),
            serde_json::from_str(include_str!("../../../examples/giraffes.json")).unwrap(),
        )
    }
    fn join(s: &mut Session, name: &str) -> (Uuid, mpsc::Receiver<ServerMessage>) {
        let (tx, rx) = mpsc::channel(32);
        let id = Uuid::new_v4();
        s.connect(id, Identity::Join(name.into()), tx, watch::channel(None).0)
            .unwrap();
        (id, rx)
    }
    #[tokio::test(start_paused = true)]
    async fn timing_scoring_and_no_early_disclosure() {
        let mut s = game();
        let (_id, _rx) = join(&mut s, "Owl");
        s.reveal();
        assert!(s.answer(Some(0), 0, 2).is_err());
        assert_eq!(s.snapshot(Some(0)).correct_answer, None);
        tokio::time::advance(Duration::from_secs(3)).await;
        s.advance_time();
        assert_eq!(s.phase, Phase::Answering);
        tokio::time::advance(Duration::from_secs(10)).await;
        s.answer(Some(0), 0, 2).unwrap();
        assert_eq!(s.phase, Phase::Results);
        assert_eq!(s.players[0].score, 750);
        assert_eq!(s.snapshot(Some(0)).correct_answer, Some(2));
        assert!(s.answer(Some(0), 0, 1).is_err());
    }
    #[tokio::test(start_paused = true)]
    async fn deadline_duplicates_and_recovery() {
        let mut s = game();
        let (_a, _rx) = join(&mut s, "A");
        let (_b, _rx2) = join(&mut s, "B");
        s.reveal();
        tokio::time::advance(Duration::from_secs(3)).await;
        s.advance_time();
        s.answer(Some(0), 0, 2).unwrap();
        assert!(s.answer(Some(0), 0, 1).is_err());
        tokio::time::advance(Duration::from_secs(20)).await;
        assert!(s.answer(Some(1), 0, 2).is_err());
        s.advance_time();
        assert_eq!(s.players[0].score, 1000);
        assert_eq!(s.players[1].score, 0);
        let (tx, _rx3) = mpsc::channel(32);
        s.connect(
            Uuid::new_v4(),
            Identity::Resume(s.players[0].token.clone()),
            tx,
            watch::channel(None).0,
        )
        .unwrap();
        assert_eq!(s.players.len(), 2);
        assert_eq!(s.snapshot(Some(0)).personal.unwrap().score, 1000);
        s.question += 1;
        s.reveal();
        assert_eq!(s.snapshot(Some(0)).correct_answer, None);
        assert_eq!(s.snapshot(Some(0)).personal.unwrap().gained, None);
    }
    #[test]
    fn score_bounds() {
        assert_eq!(super::super::score(1000, 0, 20_000), 1000);
        assert_eq!(super::super::score(1000, 20_000, 20_000), 500);
        assert_eq!(super::super::score(1000, 50_000, 20_000), 500);
    }

    #[tokio::test(start_paused = true)]
    async fn host_guards_and_complete_transitions() {
        let mut s = game();
        s.quiz.questions.truncate(1);
        let host = Uuid::new_v4();
        let (output, mut events) = mpsc::channel(32);
        s.connect(
            host,
            Identity::Host("secret".into()),
            output,
            watch::channel(None).0,
        )
        .unwrap();
        events.try_recv().unwrap(); // welcome
        s.handle(
            host,
            ClientMessage::Start {
                request_id: "empty".into(),
                revision: 0,
            },
        );
        assert!(matches!(
            events.try_recv().unwrap(),
            ServerMessage::Error { .. }
        ));
        assert_eq!(s.phase, Phase::Lobby);
        let (player, _rx) = join(&mut s, "Owl");
        s.handle(
            player,
            ClientMessage::End {
                request_id: "forbidden".into(),
            },
        );
        assert_eq!(s.phase, Phase::Lobby);
        s.handle(
            host,
            ClientMessage::Start {
                request_id: "go".into(),
                revision: 0,
            },
        );
        assert_eq!(s.phase, Phase::Reveal);
        let revision = s.revision;
        s.handle(
            host,
            ClientMessage::Start {
                request_id: "duplicate".into(),
                revision: 0,
            },
        );
        assert_eq!(s.revision, revision);
        tokio::time::advance(Duration::from_secs(3)).await;
        s.advance_time();
        assert!(s.answer(None, 0, 2).is_err());
        assert!(s.answer(Some(0), 1, 2).is_err());
        assert!(s.answer(Some(0), 0, 99).is_err());
        s.answer(Some(0), 0, 2).unwrap();
        assert_eq!(s.phase, Phase::Results);
        let revision = s.revision;
        s.handle(
            host,
            ClientMessage::Continue {
                request_id: "rank".into(),
                revision,
            },
        );
        assert_eq!(s.phase, Phase::Leaderboard);
        s.handle(
            host,
            ClientMessage::Continue {
                request_id: "duplicate".into(),
                revision,
            },
        );
        assert_eq!(s.phase, Phase::Leaderboard);
        s.handle(
            host,
            ClientMessage::Continue {
                request_id: "finish".into(),
                revision: s.revision,
            },
        );
        assert_eq!(s.phase, Phase::Podium);
        s.handle(
            host,
            ClientMessage::End {
                request_id: "end".into(),
            },
        );
        assert_eq!(s.phase, Phase::Closed);
    }

    #[tokio::test(start_paused = true)]
    async fn idle_and_completed_games_expire() {
        for (phase, seconds) in [(Phase::Lobby, 3601), (Phase::Podium, 601)] {
            let mut s = game();
            s.phase = phase;
            let (tx, rx) = mpsc::channel(8);
            let task = tokio::spawn(s.run(rx));
            tokio::task::yield_now().await;
            tokio::time::advance(Duration::from_secs(seconds)).await;
            task.await.unwrap();
            assert!(tx.is_closed());
        }
    }

    #[tokio::test]
    async fn identity_and_projection_boundaries() {
        let mut s = game();
        let (old_id, _rx) = join(&mut s, "Owl");
        let (tx, _rx2) = mpsc::channel(32);
        let new_id = Uuid::new_v4();
        let token = s.players[0].token.clone();
        s.connect(
            new_id,
            Identity::Resume(token.clone()),
            tx.clone(),
            watch::channel(None).0,
        )
        .unwrap();
        assert!(!s.peers.contains_key(&old_id));
        assert!(s.peers.contains_key(&new_id));
        assert!(
            s.connect(
                Uuid::new_v4(),
                Identity::Host(token.clone()),
                tx.clone(),
                watch::channel(None).0
            )
            .is_err()
        );
        assert!(
            s.connect(
                Uuid::new_v4(),
                Identity::Join(" owl ".into()),
                tx.clone(),
                watch::channel(None).0
            )
            .is_err()
        );
        s.reveal();
        assert!(
            s.connect(
                Uuid::new_v4(),
                Identity::Join("New owl".into()),
                tx,
                watch::channel(None).0
            )
            .is_err()
        );
        let public = serde_json::to_value(s.snapshot(None)).unwrap();
        assert!(public["personal"].is_null());
        assert!(public["correct_answer"].is_null());
        assert!(!public.to_string().contains(&token));
        assert!(!public.to_string().contains("correctAnswer"));
    }
}
