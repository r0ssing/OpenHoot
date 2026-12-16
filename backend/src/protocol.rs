use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ClientMessage {
    Authenticate {
        version: u32,
        pin: String,
        token: String,
    },
    Join {
        version: u32,
        pin: String,
        nickname: String,
    },
    Resume {
        version: u32,
        pin: String,
        token: String,
    },
    Start {
        request_id: String,
        revision: u32,
    },
    Answer {
        request_id: String,
        question_id: u32,
        answer: usize,
    },
    Continue {
        request_id: String,
        revision: u32,
    },
    End {
        request_id: String,
    },
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Welcome {
        version: u32,
        pin: String,
        token: String,
        role: String,
    },
    Snapshot {
        state: Snapshot,
    },
    Ack {
        request_id: String,
    },
    Error {
        request_id: Option<String>,
        code: String,
        message: String,
    },
    Closed {
        reason: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Lobby,
    Reveal,
    Answering,
    Results,
    Leaderboard,
    Podium,
    Closed,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct Standing {
    pub id: String,
    pub nickname: String,
    pub score: u32,
    pub rank: u32,
    pub connected: bool,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct PublicQuestion {
    pub id: u32,
    pub text: String,
    pub answers: Vec<String>,
    pub time_limit: u32,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct Personal {
    pub id: String,
    pub answer: Option<usize>,
    pub gained: Option<u32>,
    pub rank: u32,
    pub score: u32,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct Snapshot {
    pub pin: String,
    pub title: String,
    pub phase: Phase,
    pub revision: u32,
    pub question_count: u32,
    pub question: Option<PublicQuestion>,
    pub standings: Vec<Standing>,
    pub host_connected: bool,
    pub answered_count: u32,
    pub correct_answer: Option<usize>,
    pub distribution: Option<Vec<u32>>,
    pub personal: Option<Personal>,
    // JSON numbers are safe here: Unix milliseconds remain below 2^53.
    pub server_time: f64,
    pub deadline: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_protocol() {
        ClientMessage::export_all_to("../frontend/src/generated").unwrap();
        ServerMessage::export_all_to("../frontend/src/generated").unwrap();
        crate::quiz::Quiz::export_all_to("../frontend/src/generated").unwrap();
    }
}
