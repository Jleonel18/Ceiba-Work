//! A server that speaks like a provider, and what it is asked.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use ceiba_ai::application::ports::Prompt;
use ceiba_ai::domain::{ApiKey, Idea, IdeaKind, Reply, Turn};
use serde_json::Value;

/// Gives the answers in order, and keeps what it was sent: the head and the
/// body of each request.
pub struct Server {
    pub address: String,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

pub fn server(answers: Vec<(u16, Value)>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&asked);
    std::thread::spawn(move || {
        for (status, answer) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut bytes = Vec::new();
            let (head, length) = loop {
                let mut piece = [0; 4096];
                let read = stream.read(&mut piece).unwrap();
                bytes.extend_from_slice(&piece[..read]);
                let end = bytes.windows(4).position(|four| four == b"\r\n\r\n");
                if let Some(end) = end {
                    let head = String::from_utf8(bytes.drain(..end + 4).collect()).unwrap();
                    let head = head.to_lowercase();
                    let length = head
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length: "))
                        .map_or(0, |length| length.parse().unwrap());
                    break (head, length);
                }
            };
            while bytes.len() < length {
                let mut piece = [0; 4096];
                let read = stream.read(&mut piece).unwrap();
                bytes.extend_from_slice(&piece[..read]);
            }
            let body = String::from_utf8(bytes).unwrap();
            kept.lock().unwrap().push((head, body));
            let wait = answer["retry_after"].as_u64();
            let wait = wait.map_or_else(String::new, |wait| format!("retry-after: {wait}\r\n"));
            let answer = answer.to_string();
            write!(
                stream,
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\n\
                 content-length: {}\r\nconnection: close\r\n{wait}\
                 location: https://elsewhere.example/\r\n\r\n{answer}",
                answer.len()
            )
            .unwrap();
        }
    });
    Server { address, asked }
}

impl Server {
    pub fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }
}

pub fn key() -> ApiKey {
    ApiKey::new("sk-secret").unwrap()
}

pub fn prompt() -> Prompt {
    let idea = Idea::new(IdeaKind::Story, "Entrar", "Con correo").unwrap();
    Prompt {
        instructions: "Be brief.".into(),
        project: "Project APP\n".to_owned(),
        before: vec![
            Turn::Person("Dame ideas".to_owned()),
            Turn::Assistant(Reply {
                text: "Una:".to_owned(),
                ideas: vec![idea],
            }),
        ],
        details: "Now it is today.\n".to_owned(),
        question: "¿Otra?".to_owned(),
    }
}
