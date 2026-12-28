//! A server that speaks like GitHub or like a provider, as far as the
//! scenarios need.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;

use serde_json::{Value, json};

/// Answers each request with what `answer` says of its body, and gives its
/// address.
fn serve(answer: impl Fn(&Value) -> (u16, Value) + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = BufReader::new(stream.unwrap());
            let mut length = 0;
            loop {
                let mut line = String::new();
                stream.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                let line = line.to_ascii_lowercase();
                if let Some(value) = line.trim().strip_prefix("content-length: ") {
                    length = value.parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            stream.read_exact(&mut body).unwrap();
            let (status, answer) = answer(&serde_json::from_slice(&body).unwrap());
            let answer = answer.to_string();
            let _ = write!(
                stream.get_mut(),
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            );
        }
    });
    address
}

fn page(nodes: Value) -> Value {
    json!({"nodes": nodes, "pageInfo": {"hasNextPage": false, "endCursor": null}})
}

/// A GitHub with that repository, and a little of everything in it.
pub fn github(repository: String) -> String {
    let commit = json!({
        "oid": "abc", "message": "TIE-1: pagar", "url": "https://github.com/c/abc",
        "committedDate": "2026-12-01T10:00:00Z",
        "author": {"name": "Luis", "user": null},
    });
    let pull = move |number: u32, state: &str| {
        json!({
            "number": number, "title": "Pagar", "state": state, "isDraft": false,
            "url": "https://github.com/p", "headRefName": "tie-1",
            "updatedAt": "2026-12-02T10:00:00Z", "reviewDecision": "APPROVED",
            "author": {"login": "luis"}, "recent": {"nodes": []},
            "latest": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]},
        })
    };
    serve(move |question| {
        let query = question["query"].as_str().unwrap();
        let data = if query.contains("defaultBranchRef") {
            json!({"defaultBranchRef": {"target": {"history": page(json!([commit]))}}})
        } else if query.contains("refs(") {
            let branch = json!({
                "name": "tie-1", "repository": {"url": "https://github.com/r"},
                "target": {"history": {"nodes": [commit]}},
            });
            json!({"refs": page(json!([branch]))})
        } else if query.contains("[OPEN]") {
            json!({"pullRequests": page(json!([pull(1, "OPEN")]))})
        } else if query.contains("pullRequests") {
            json!({"pullRequests": page(json!([pull(2, "MERGED")]))})
        } else {
            json!({"nameWithOwner": repository})
        };
        (200, json!({"data": {"repository": data}}))
    })
}

/// A GitHub that does not know the token.
pub fn github_that_refuses() -> String {
    serve(|_| (401, json!({"message": "Bad credentials"})))
}

/// Claude, which answers every question the same.
pub fn provider() -> String {
    let written = json!({
        "text": "Una:",
        "ideas": [{"type": "story", "title": "Entrar", "description": "Con correo"}],
    });
    serve(move |_| {
        let message = json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude",
            "content": [{"type": "text", "text": written.to_string(), "citations": null}],
            "stop_reason": "end_turn", "stop_sequence": null,
            "usage": {"input_tokens": 1, "output_tokens": 1},
        });
        (200, message)
    })
}

/// Claude, which does not know the key.
pub fn provider_that_refuses() -> String {
    serve(|_| {
        let error = json!({"type": "authentication_error", "message": "invalid x-api-key"});
        let body = json!({"type": "error", "request_id": "req_1", "error": error});
        (401, body)
    })
}
