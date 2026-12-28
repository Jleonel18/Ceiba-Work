//! Signs the programs of the plugins for a release. Not part of the
//! application.
//!
//! ```text
//! sign_programs new-key <file>
//! sign_programs sign <plugin> <version> <system> <program>
//! sign_programs verify <plugin> <version> <system> <program>
//! ```
//!
//! `new-key` writes the private key, in base64, to a new file, and prints
//! the public one in hex. `sign` reads the private key from
//! `CEIBA_PLUGIN_SIGNING_KEY` and writes `<program>.sig`. `verify` checks it
//! with the key of this build.

use std::error::Error;
use std::fs;
use std::io::Write;
use std::process::ExitCode;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ceiba_plugin_programs::{ceiba_key, sign};

const SIGNING_KEY: &str = "CEIBA_PLUGIN_SIGNING_KEY";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let done = match arguments[..] {
        ["new-key", file] => new_key(file),
        ["sign", plugin, version, system, program] => sign_one(plugin, version, system, program),
        ["verify", plugin, version, system, program] => verify(plugin, version, system, program),
        _ => {
            Err("usage: new-key <file> | sign|verify <plugin> <version> <system> <program>".into())
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("sign_programs: {error}");
            ExitCode::FAILURE
        }
    }
}

fn new_key(file: &str) -> Result<(), Box<dyn Error>> {
    let (private, public) = sign::new_key().map_err(|_| "the key could not be made")?;
    let mut options = fs::OpenOptions::new();
    // Never over a key that is there.
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    writeln!(options.open(file)?, "{}", STANDARD.encode(private))?;
    println!("{}", public.to_hex());
    Ok(())
}

fn sign_one(
    plugin: &str,
    version: &str,
    system: &str,
    program: &str,
) -> Result<(), Box<dyn Error>> {
    let private = std::env::var(SIGNING_KEY).map_err(|_| format!("{SIGNING_KEY} is not set"))?;
    let private = STANDARD
        .decode(private.trim())
        .map_err(|_| format!("{SIGNING_KEY} is not base64"))?;
    let signature = sign::sign(&private, plugin, version, system, &fs::read(program)?)
        .map_err(|_| format!("{SIGNING_KEY} is not a signing key"))?;
    fs::write(format!("{program}.sig"), signature)?;
    Ok(())
}

fn verify(plugin: &str, version: &str, system: &str, program: &str) -> Result<(), Box<dyn Error>> {
    let key = ceiba_key().ok_or("this build has no key")?;
    let signature = fs::read(format!("{program}.sig"))?;
    if !key.verifies(plugin, version, system, &fs::read(program)?, &signature) {
        return Err("the signature does not verify".into());
    }
    Ok(())
}
