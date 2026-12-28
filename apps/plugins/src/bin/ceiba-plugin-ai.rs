//! The program of the AI plugin (D91): one question in its input, one answer
//! in its output.

use std::process::ExitCode;

use ceiba_ai_providers::{AiProviders, Provider};
use ceiba_plugin_programs::serve_ai;

/// The same variable as the server's, for a gateway to Claude.
const AI_API_URL: &str = "CEIBA_AI_API_URL";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let address = std::env::var_os(AI_API_URL)
        .map(|value| value.to_string_lossy().into_owned())
        .filter(|value| !value.is_empty());
    let ai = match address {
        None => AiProviders::default(),
        Some(address) => match AiProviders::default().with(Provider::Claude, &address) {
            Ok(ai) => ai,
            Err(_) => {
                eprintln!("ceiba-plugin-ai: {AI_API_URL} is not the address of an API");
                return ExitCode::FAILURE;
            }
        },
    };
    match serve_ai(&ai, tokio::io::stdin(), tokio::io::stdout()).await {
        Ok(()) => ExitCode::SUCCESS,
        // These errors never hold what was asked.
        Err(error) => {
            eprintln!("ceiba-plugin-ai: {error}");
            ExitCode::FAILURE
        }
    }
}
