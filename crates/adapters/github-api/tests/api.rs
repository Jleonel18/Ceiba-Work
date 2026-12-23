//! The adapter against a server that answers as GitHub does.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

use ceiba_github::application::ports::{GitHub, GitHubError, Since};
use ceiba_github::domain::{AccessToken, Checks, PullState, RepositoryName, Review};
use ceiba_github_api::{GitHubApi, InvalidApi};
use ceiba_kernel::Timestamp;
use serde_json::{Value, json};

type Seen = Arc<Mutex<Vec<(String, Value)>>>;

/// Answers each question with `answer`, and writes down its authorization
/// and its body.
fn serve(answer: impl Fn(&Value) -> (&'static str, String) + Send + 'static) -> (GitHubApi, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let seen = Seen::default();
    let writes = Arc::clone(&seen);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = BufReader::new(stream.unwrap());
            let (mut length, mut authorization) = (0, String::new());
            loop {
                let mut line = String::new();
                stream.read_line(&mut line).unwrap();
                let Some((name, value)) = line.trim().split_once(": ") else {
                    if line.trim().is_empty() {
                        break;
                    }
                    assert_eq!(line.trim(), "POST /graphql HTTP/1.1");
                    continue;
                };
                match name.to_ascii_lowercase().as_str() {
                    "content-length" => length = value.parse().unwrap(),
                    "authorization" => authorization = value.to_owned(),
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            stream.read_exact(&mut body).unwrap();
            let body: Value = serde_json::from_slice(&body).unwrap();
            let (head, text) = answer(&body);
            writes.lock().unwrap().push((authorization, body));
            let length = text.len();
            let head = format!("HTTP/1.1 {head}\r\nConnection: close\r\nContent-Length: {length}");
            let _ = write!(stream.get_mut(), "{head}\r\n\r\n{text}");
        }
    });
    (GitHubApi::at(&address).unwrap(), seen)
}

fn name() -> RepositoryName {
    RepositoryName::parse("acme/tienda").unwrap()
}

fn token() -> AccessToken {
    AccessToken::new("gh-secret").unwrap()
}

async fn find(head: &'static str, body: Value) -> Result<RepositoryName, GitHubError> {
    let (api, _) = serve(move |_| (head, body.to_string()));
    api.find(&name(), &token()).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_is_found_with_its_token() {
    let (api, seen) = serve(|_| {
        let data = json!({"data": {"repository": {"nameWithOwner": "Acme/Tienda"}}});
        ("200 OK", data.to_string())
    });
    let found = api.find(&name(), &token()).await.unwrap();
    assert_eq!(found.to_string(), "Acme/Tienda");
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].0, "Bearer gh-secret");
    let variables = &seen[0].1["variables"];
    assert_eq!(*variables, json!({"owner": "acme", "name": "tienda"}));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_github_refuses_is_told_apart() {
    let nothing = || json!({"message": "no"});
    let error = |kind| json!({"data": {"repository": null}, "errors": [{"type": kind}]});
    let cases = [
        ("401 Unauthorized", nothing(), GitHubError::TokenRefused),
        ("403 Forbidden", nothing(), GitHubError::RepositoryNotFound),
        (
            "403 Forbidden\r\nx-ratelimit-remaining: 0",
            nothing(),
            GitHubError::RateLimited,
        ),
        (
            "403 Forbidden\r\nRetry-After: 60",
            nothing(),
            GitHubError::RateLimited,
        ),
        ("429 Too Many", nothing(), GitHubError::RateLimited),
        (
            "200 OK",
            error("NOT_FOUND"),
            GitHubError::RepositoryNotFound,
        ),
        ("200 OK", error("RATE_LIMITED"), GitHubError::RateLimited),
    ];
    for (head, body, expected) in cases {
        assert_eq!(find(head, body).await, Err(expected), "{head}");
    }
    // The token follows nobody elsewhere.
    for head in [
        "502 Bad Gateway",
        "302 Found\r\nLocation: http://127.0.0.1:1/",
    ] {
        let answer = find(head, nothing()).await;
        assert!(matches!(answer, Err(GitHubError::Unreachable(_))), "{head}");
    }
    let nobody = GitHubApi::at("http://127.0.0.1:1").unwrap();
    let answer = nobody.find(&name(), &token()).await;
    let Err(GitHubError::Unreachable(detail)) = answer else {
        panic!("{answer:?}");
    };
    assert!(!detail.contains("gh-secret"));
}

fn commit(message: &str) -> Value {
    json!({
        "oid": message.to_lowercase(), "message": message,
        "url": "https://github.com/acme/tienda/commit/1",
        "committedDate": "2026-12-01T10:00:00Z",
        "author": {"name": "Luis", "user": null},
    })
}

fn pull(number: u32, state: &str, updated: &str) -> Value {
    json!({
        "number": number, "title": "Pagar", "state": state, "isDraft": number == 2,
        "url": format!("https://github.com/acme/tienda/pull/{number}"),
        "headRefName": "pagar", "updatedAt": updated,
        "reviewDecision": "CHANGES_REQUESTED", "author": {"login": "luis"},
        "recent": {"nodes": [{"commit": commit("TIE-1")}]},
        "latest": {"nodes": [{"commit": {"statusCheckRollup": {"state": "ERROR"}}}]},
    })
}

fn page(nodes: Vec<Value>, next: Option<&str>) -> Value {
    json!({"nodes": nodes, "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next}})
}

#[tokio::test(flavor = "multi_thread")]
async fn the_activity_is_read_page_by_page() {
    let (api, seen) = serve(|question| {
        let query = question["query"].as_str().unwrap();
        let after = question["variables"]["after"].as_str();
        let repository = if query.contains("defaultBranchRef") {
            let history = match after {
                None => page(vec![commit("A")], Some("two")),
                Some("two") => page(vec![commit("B")], None),
                Some(other) => panic!("{other}"),
            };
            json!({"defaultBranchRef": {"target": {"history": history}}})
        } else if query.contains("refs(") {
            let branch = json!({
                "name": "tie-1/a#b", "repository": {"url": "https://github.com/acme/tienda"},
                "target": {"history": {"nodes": [commit("C")]}},
            });
            json!({"refs": page(vec![branch], None)})
        } else if query.contains("[OPEN]") {
            let open = |number| pull(number, "OPEN", "2026-12-01T10:00:00Z");
            json!({"pullRequests": page(vec![open(1), open(2), open(3)], None)})
        } else {
            // The last one is from before: no more pages are asked for.
            let nodes = vec![
                pull(3, "MERGED", "2026-12-02T10:00:00Z"),
                pull(4, "CLOSED", "2026-12-01T10:00:00Z"),
                pull(5, "CLOSED", "2026-11-01T10:00:00Z"),
            ];
            json!({"pullRequests": page(nodes, Some("more"))})
        };
        // One field that the token may not see.
        let errors = json!([{"type": "FORBIDDEN", "message": "statusCheckRollup"}]);
        let body = json!({"data": {"repository": repository}, "errors": errors});
        ("200 OK", body.to_string())
    });
    let since = Since {
        commits: Timestamp::parse_rfc3339("2026-10-01T00:00:00Z").unwrap(),
        pulls: Timestamp::parse_rfc3339("2026-11-15T00:00:00Z").unwrap(),
    };
    let activity = api.activity(&name(), &token(), since).await.unwrap();

    let messages: Vec<_> = activity.commits.iter().map(|one| &one.message).collect();
    assert_eq!(messages, ["A", "B"]);
    assert_eq!(activity.commits[0].author.as_deref(), Some("Luis"));
    assert!(activity.all_branches);
    assert_eq!(
        activity.branches[0].url,
        "https://github.com/acme/tienda/tree/tie-1/a%23b"
    );
    assert_eq!(activity.branches[0].commits.len(), 1);
    let pulls: Vec<_> = activity
        .pulls
        .iter()
        .map(|one| (one.number, one.status.state))
        .collect();
    assert_eq!(
        pulls,
        [
            (1, PullState::Open),
            (2, PullState::Draft),
            (3, PullState::Merged),
            (4, PullState::Closed)
        ]
    );
    let first = &activity.pulls[0];
    assert_eq!(first.status.checks, Some(Checks::Failure));
    assert_eq!(first.status.review, Some(Review::ChangesRequested));
    assert_eq!(first.commits[0].message, "TIE-1");
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 5);
    let from = seen[0].1["variables"]["since"].as_str().unwrap();
    assert!(from.starts_with("2026-10-01T00:00:00"), "{from}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_repository_has_nothing() {
    let (api, _) = serve(|question| {
        let query = question["query"].as_str().unwrap();
        let repository = if query.contains("defaultBranchRef") {
            json!({"defaultBranchRef": null})
        } else if query.contains("refs(") {
            json!({"refs": page(Vec::new(), None)})
        } else {
            json!({"pullRequests": page(Vec::new(), None)})
        };
        let body = json!({"data": {"repository": repository}});
        ("200 OK", body.to_string())
    });
    let since = Since {
        commits: Timestamp::UNIX_EPOCH,
        pulls: Timestamp::UNIX_EPOCH,
    };
    let activity = api.activity(&name(), &token(), since).await.unwrap();
    assert!(activity.commits.is_empty() && activity.branches.is_empty());
    assert!(activity.all_branches && activity.pulls.is_empty());
}

#[test]
fn an_address_that_is_not_one_is_refused() {
    assert!(GitHubApi::at("https://git.example/api/").is_ok());
    for address in [
        "",
        "git.example",
        "ftp://git.example",
        "https://",
        "https://a/?b=",
    ] {
        assert!(
            matches!(GitHubApi::at(address), Err(InvalidApi)),
            "{address}"
        );
    }
}
