//! The program's side: one question in, one answer out.

use std::io;

use ceiba_ai::application::ports::AiProvider;
use ceiba_github::application::ports::GitHub;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::wire;

/// The biggest question that is read: a whole project told to a model is far
/// smaller.
const QUESTION_LIMIT: u64 = 25 * 1024 * 1024;

/// Answers the question that `input` holds, with what `github` says.
pub async fn serve_github(
    github: &impl GitHub,
    input: impl AsyncRead + Unpin,
    output: impl AsyncWrite + Unpin,
) -> io::Result<()> {
    let question: wire::GitHubQuestion = read(input).await?;
    let answer = question.ask(github).await.ok_or_else(unreadable)?;
    write(&answer, output).await
}

/// Answers the question that `input` holds, with what `ai` says.
pub async fn serve_ai(
    ai: &impl AiProvider,
    input: impl AsyncRead + Unpin,
    output: impl AsyncWrite + Unpin,
) -> io::Result<()> {
    let question: wire::AiQuestion = read(input).await?;
    let answer = question.ask(ai).await.ok_or_else(unreadable)?;
    write(&answer, output).await
}

/// Never what was in it: it holds a secret.
fn unreadable() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "unreadable question")
}

async fn read<T: DeserializeOwned>(input: impl AsyncRead + Unpin) -> io::Result<T> {
    let mut bytes = Vec::new();
    input
        .take(QUESTION_LIMIT + 1)
        .read_to_end(&mut bytes)
        .await?;
    if bytes.len() as u64 > QUESTION_LIMIT {
        return Err(unreadable());
    }
    serde_json::from_slice(&bytes).map_err(|_| unreadable())
}

async fn write(answer: &impl Serialize, mut output: impl AsyncWrite + Unpin) -> io::Result<()> {
    let bytes = serde_json::to_vec(answer)?;
    output.write_all(&bytes).await?;
    output.flush().await
}
