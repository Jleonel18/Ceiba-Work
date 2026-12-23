//! JSON-RPC as MCP writes it over HTTP, in its two ways: the revisions that
//! open with `initialize` (2025-06-18 and 2025-11-25) and the one where each
//! request says its version and is checked against its headers (2026-07-28).
//! Neither keeps anything between requests here.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

/// The revision without `initialize`.
const MODERN: &str = "2026-07-28";
/// The ones with it, the latest first. 2025-03-26 is not one of them: it
/// makes servers accept several messages at once.
const WITH_HANDSHAKE: [&str; 2] = ["2025-11-25", "2025-06-18"];

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

pub(super) const INVALID_REQUEST: i32 = -32600;
pub(super) const METHOD_NOT_FOUND: i32 = -32601;
pub(super) const INVALID_PARAMS: i32 = -32602;
const HEADER_MISMATCH: i32 = -32020;
const UNSUPPORTED_VERSION: i32 = -32022;

/// A message as it came: its body and the headers that repeat part of it.
#[derive(Debug, Clone, Copy)]
pub struct Incoming<'a> {
    pub body: &'a Value,
    /// `MCP-Protocol-Version`.
    pub version: Option<&'a str>,
    /// `Mcp-Method`.
    pub method: Option<&'a str>,
    /// `Mcp-Name`.
    pub name: Option<&'a str>,
}

/// The HTTP status an answer goes with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerStatus {
    Ok,
    BadRequest,
    NotFound,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// It was a notification: there is nothing to say.
    Accepted,
    Message(AnswerStatus, Value),
}

/// A request that can be answered.
#[derive(Debug, Clone, Copy)]
pub(super) struct Request<'a> {
    id: &'a Value,
    pub(super) method: &'a str,
    pub(super) params: Option<&'a Map<String, Value>>,
    modern: bool,
}

fn error(
    id: &Value,
    status: AnswerStatus,
    code: i32,
    message: &str,
    data: Option<Value>,
) -> Answer {
    let mut error = json!({ "code": code, "message": message });
    if let (Some(data), Some(error)) = (data, error.as_object_mut()) {
        error.insert("data".to_owned(), data);
    }
    Answer::Message(
        status,
        json!({ "jsonrpc": "2.0", "id": id, "error": error }),
    )
}

fn supported() -> Vec<&'static str> {
    std::iter::once(MODERN).chain(WITH_HANDSHAKE).collect()
}

/// A header value, which may come wrapped as `=?base64?…?=`; `None` if the
/// wrapping holds no text.
fn unwrapped(value: &str) -> Option<String> {
    let Some(inner) = value
        .strip_prefix("=?base64?")
        .and_then(|rest| rest.strip_suffix("?="))
    else {
        return Some(value.to_owned());
    };
    STANDARD
        .decode(inner)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
}

/// The request in `incoming`, or the answer it already deserves.
pub(super) fn read<'a>(incoming: &Incoming<'a>) -> Result<Request<'a>, Answer> {
    let bad = |id: &Value, code, message: &str| {
        Err(error(id, AnswerStatus::BadRequest, code, message, None))
    };
    let message = incoming.body.as_object();
    let field = |name: &str| message.and_then(|message| message.get(name));
    let version_of_rpc = field("jsonrpc").and_then(Value::as_str);
    let (Some("2.0"), Some(method)) = (version_of_rpc, field("method").and_then(Value::as_str))
    else {
        return bad(&Value::Null, INVALID_REQUEST, "Not a JSON-RPC 2.0 request");
    };
    let Some(id) = field("id") else {
        return Err(Answer::Accepted);
    };
    if !id.is_string() && !id.is_i64() && !id.is_u64() {
        return bad(
            &Value::Null,
            INVALID_REQUEST,
            "The id must be text or a whole number",
        );
    }
    let params = match field("params") {
        None => None,
        Some(Value::Object(params)) => Some(params),
        Some(_) => return bad(id, INVALID_PARAMS, "The params must be an object"),
    };
    let meta = params
        .and_then(|params| params.get("_meta"))
        .and_then(Value::as_object);
    let said = meta
        .and_then(|meta| meta.get(META_VERSION))
        .and_then(Value::as_str);
    // Only the revision without the handshake says its version in the body.
    let version = said.or(incoming.version);
    if let Some(version) = version
        && version != MODERN
        && (said.is_some() || !WITH_HANDSHAKE.contains(&version))
    {
        return Err(error(
            id,
            AnswerStatus::BadRequest,
            UNSUPPORTED_VERSION,
            "Unsupported protocol version",
            Some(json!({ "supported": supported(), "requested": version })),
        ));
    }
    let modern = version == Some(MODERN);
    if modern {
        let has_capabilities =
            meta.is_some_and(|meta| meta.get(META_CAPABILITIES).is_some_and(Value::is_object));
        if said.is_none() || !has_capabilities {
            return bad(
                id,
                INVALID_PARAMS,
                "The _meta must have the protocol version and the client capabilities",
            );
        }
        let name = (method == "tools/call")
            .then(|| params.and_then(|params| params.get("name")))
            .flatten()
            .and_then(Value::as_str);
        let same = |header: Option<&str>, body: &str| {
            header
                .and_then(unwrapped)
                .is_some_and(|header| header == body)
        };
        let wrong = if incoming.version != said {
            Some("MCP-Protocol-Version")
        } else if incoming.method != Some(method) {
            Some("Mcp-Method")
        } else if name.is_some_and(|name| !same(incoming.name, name)) {
            Some("Mcp-Name")
        } else {
            None
        };
        if let Some(header) = wrong {
            let message = format!("Header mismatch: {header} does not say what the body says");
            return bad(id, HEADER_MISMATCH, &message);
        }
    }
    Ok(Request {
        id,
        method,
        params,
        modern,
    })
}

fn server() -> Value {
    json!({ "name": "ceiba-work", "title": "Ceiba Work", "version": env!("CARGO_PKG_VERSION") })
}

impl Request<'_> {
    pub(super) fn param(&self, name: &str) -> Option<&Value> {
        self.params.and_then(|params| params.get(name))
    }

    pub(super) fn result(&self, mut result: Value) -> Answer {
        if let (true, Some(result)) = (self.modern, result.as_object_mut()) {
            result.insert("resultType".to_owned(), json!("complete"));
            result.insert("_meta".to_owned(), json!({ META_SERVER: server() }));
        }
        Answer::Message(
            AnswerStatus::Ok,
            json!({ "jsonrpc": "2.0", "id": self.id, "result": result }),
        )
    }

    pub(super) fn invalid_params(&self, message: &str) -> Answer {
        error(self.id, AnswerStatus::Ok, INVALID_PARAMS, message, None)
    }

    /// What does not exist is a 404 only since the revision that says so.
    fn unknown_method(&self) -> Answer {
        let status = if self.modern {
            AnswerStatus::NotFound
        } else {
            AnswerStatus::Ok
        };
        error(self.id, status, METHOD_NOT_FOUND, "Method not found", None)
    }

    /// The requests about the server itself.
    pub(super) fn about_the_server(&self, instructions: &str) -> Answer {
        let capabilities = json!({ "tools": {} });
        match (self.method, self.modern) {
            ("initialize", false) => {
                let asked = self.param("protocolVersion").and_then(Value::as_str);
                let agreed = WITH_HANDSHAKE
                    .into_iter()
                    .find(|known| Some(*known) == asked)
                    .unwrap_or(WITH_HANDSHAKE[0]);
                self.result(json!({
                    "protocolVersion": agreed,
                    "capabilities": capabilities,
                    "serverInfo": server(),
                    "instructions": instructions,
                }))
            }
            ("ping", false) => self.result(json!({})),
            ("server/discover", true) => self.result(self.cacheable(json!({
                "supportedVersions": supported(),
                "capabilities": capabilities,
                "instructions": instructions,
            }))),
            _ => self.unknown_method(),
        }
    }

    /// A result a client may keep for a while. It depends on the token.
    pub(super) fn cacheable(&self, mut result: Value) -> Value {
        if let (true, Some(result)) = (self.modern, result.as_object_mut()) {
            result.insert("ttlMs".to_owned(), json!(300_000));
            result.insert("cacheScope".to_owned(), json!("private"));
        }
        result
    }
}
