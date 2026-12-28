//! The program of the GitHub plugin (D91): one question in its input, one
//! answer in its output.

use std::process::ExitCode;

use ceiba_github_api::GitHubApi;
use ceiba_plugin_programs::serve_github;

/// The same variable as the server's, for a GitHub Enterprise Server.
const GITHUB_API_URL: &str = "CEIBA_GITHUB_API_URL";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let address = std::env::var_os(GITHUB_API_URL)
        .map(|value| value.to_string_lossy().into_owned())
        .filter(|value| !value.is_empty());
    let github = match address {
        None => GitHubApi::default(),
        Some(address) => match GitHubApi::at(&address) {
            Ok(github) => github,
            Err(_) => {
                eprintln!("ceiba-plugin-github: {GITHUB_API_URL} is not the address of an API");
                return ExitCode::FAILURE;
            }
        },
    };
    match serve_github(&github, tokio::io::stdin(), tokio::io::stdout()).await {
        Ok(()) => ExitCode::SUCCESS,
        // These errors never hold what was asked.
        Err(error) => {
            eprintln!("ceiba-plugin-github: {error}");
            ExitCode::FAILURE
        }
    }
}
