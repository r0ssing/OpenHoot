use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Quiz {
    pub schema_version: u32,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub questions: Vec<Question>,
}

#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Question {
    pub question: String,
    pub time_limit: u32,
    pub points: u32,
    pub answers: Vec<String>,
    pub correct_answer: usize,
}

impl Quiz {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err("schemaVersion: only version 1 is supported".into());
        }
        text(&self.title, 120, "title")?;
        if self.description.chars().count() > 500 {
            return Err("description: must be at most 500 characters".into());
        }
        if !(1..=100).contains(&self.questions.len()) {
            return Err("questions: provide between 1 and 100 questions".into());
        }
        for (i, q) in self.questions.iter().enumerate() {
            let path = format!("questions[{i}]");
            text(&q.question, 300, &format!("{path}.question"))?;
            if !(5..=120).contains(&q.time_limit) {
                return Err(format!("{path}.timeLimit: expected 5–120 seconds"));
            }
            if !(1..=2000).contains(&q.points) {
                return Err(format!("{path}.points: expected an integer from 1 to 2000"));
            }
            if !(2..=4).contains(&q.answers.len()) {
                return Err(format!("{path}.answers: provide 2–4 answers"));
            }
            for (j, answer) in q.answers.iter().enumerate() {
                text(answer, 160, &format!("{path}.answers[{j}]"))?;
            }
            if q.correct_answer >= q.answers.len() {
                return Err(format!(
                    "{path}.correctAnswer: expected an index from 0 to {}",
                    q.answers.len() - 1
                ));
            }
        }
        Ok(())
    }
}

pub fn text(value: &str, max: usize, path: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.chars().count() > max || value.chars().any(char::is_control)
    {
        return Err(format!(
            "{path}: provide 1–{max} characters, without control characters"
        ));
    }
    Ok(())
}
