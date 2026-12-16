use super::session::{Command, Session};
use crate::quiz::Quiz;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::{Mutex, mpsc};
use uuid::Uuid;

#[derive(Clone, Default)]
pub struct Registry(pub Arc<Mutex<HashMap<String, mpsc::Sender<Command>>>>);

impl Registry {
    pub async fn create(&self, quiz: Quiz) -> Result<(String, String), String> {
        let mut games = self.0.lock().await;
        games.retain(|_, handle| !handle.is_closed());
        if games.len() >= 100 {
            return Err("The laboratory is full. Try again shortly.".into());
        }
        let pin = loop {
            let n = Uuid::new_v4().as_u128();
            // Rejection sampling avoids modulo bias; pins are identifiers, not credentials.
            if n >= u128::MAX - u128::MAX % 900_000 {
                continue;
            }
            let candidate = (100_000 + n % 900_000).to_string();
            if !games.contains_key(&candidate) {
                break candidate;
            }
        };
        let token = Uuid::new_v4().to_string();
        let (tx, rx) = mpsc::channel(512);
        games.insert(pin.clone(), tx);
        tokio::spawn(Session::new(pin.clone(), token.clone(), quiz).run(rx));
        Ok((pin, token))
    }

    pub async fn get(&self, pin: &str) -> Option<mpsc::Sender<Command>> {
        self.0
            .lock()
            .await
            .get(pin)
            .filter(|tx| !tx.is_closed())
            .cloned()
    }

    pub async fn shutdown(&self) {
        for handle in self.0.lock().await.values() {
            let _ = handle.send(Command::Shutdown).await;
        }
    }
}
