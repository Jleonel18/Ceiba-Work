//! The configuration of the server, read from the environment at startup.
//!
//! Parsing is one pure function over a lookup ([`config_from`]), so it is
//! tested without touching the environment of the process. A bad value
//! stops the server at startup with a clear message: a value the HTTP
//! adapter would ignore or misread is never accepted silently.

use std::fmt;
use std::net::SocketAddr;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::time::Duration;

use axum::http::HeaderName;
use ceiba_ai_providers::{AiProviders, Provider};
use ceiba_github_api::GitHubApi;
use ceiba_http::MetricsToken;
use ceiba_plugins::domain::{InstalledPlugins, Plugin};
use ceiba_security::SecretVault;
use ceiba_smtp::{InvalidMailSettings, SmtpMailer};
use ceiba_wiring::{BuiltIn, DEFAULT_BACKUP_KEEP, DEFAULT_GITHUB_SYNC, GitHubSettings};

pub const DATABASE_URL: &str = "CEIBA_DATABASE_URL";
pub const LISTEN: &str = "CEIBA_LISTEN";
pub const INSECURE_COOKIES: &str = "CEIBA_INSECURE_COOKIES";
pub const ALLOWED_ORIGINS: &str = "CEIBA_ALLOWED_ORIGINS";
pub const CLIENT_IP_HEADER: &str = "CEIBA_CLIENT_IP_HEADER";
pub const MAX_PASSWORD_CHECKS: &str = "CEIBA_MAX_PASSWORD_CHECKS";
pub const WEB_DIR: &str = "CEIBA_WEB_DIR";
pub const METRICS_TOKEN: &str = "CEIBA_METRICS_TOKEN";
pub const BACKUP_DIR: &str = "CEIBA_BACKUP_DIR";
pub const BACKUP_KEEP: &str = "CEIBA_BACKUP_KEEP";
pub const ATTACHMENTS_MAX_MIB: &str = "CEIBA_ATTACHMENTS_MAX_MIB";
pub const MAX_OWNED_ORGANIZATIONS: &str = "CEIBA_MAX_OWNED_ORGANIZATIONS";
pub const SECRET_KEY: &str = "CEIBA_SECRET_KEY";
pub const PLUGINS: &str = "CEIBA_PLUGINS";
pub const AI_API_URL: &str = "CEIBA_AI_API_URL";
pub const GITHUB_API_URL: &str = "CEIBA_GITHUB_API_URL";
pub const GITHUB_SYNC_MINUTES: &str = "CEIBA_GITHUB_SYNC_MINUTES";

pub const SMTP_URL: &str = "CEIBA_SMTP_URL";
pub const MAIL_FROM: &str = "CEIBA_MAIL_FROM";
pub const PUBLIC_URL: &str = "CEIBA_PUBLIC_URL";

/// Where the server listens when `CEIBA_LISTEN` is not set: only this
/// machine, so a fresh install is not exposed before its operator decides.
pub const DEFAULT_LISTEN: &str = "127.0.0.1:8080";

/// The URL of the database. It may hold a password, so it is never printed:
/// its `Debug` hides it, and only [`Self::expose`] gives it out.
#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseUrl(String);

impl DatabaseUrl {
    /// The URL, for connecting only.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for DatabaseUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DatabaseUrl(<hidden>)")
    }
}

/// How the email plugin sends (E15-1, D75).
#[derive(Debug, Clone)]
pub struct MailConfig {
    /// `CEIBA_SMTP_URL`, which may hold a password and is never shown, and
    /// `CEIBA_MAIL_FROM`.
    pub mailer: SmtpMailer,
    /// `CEIBA_PUBLIC_URL`: where people open Ceiba, for the links of the
    /// emails. Without a final slash.
    pub public_url: String,
}

/// What the operator decides about the server.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// `CEIBA_DATABASE_URL`, required: a `postgres://` or `postgresql://` URL.
    pub database_url: DatabaseUrl,
    /// `CEIBA_LISTEN`: the socket address to listen on.
    pub listen: SocketAddr,
    /// Off only with `CEIBA_INSECURE_COOKIES=1`, to develop without HTTPS
    /// (D27).
    pub secure_cookies: bool,
    /// `CEIBA_ALLOWED_ORIGINS`: comma-separated origins, besides the
    /// server's own, whose pages may send writes.
    pub allowed_origins: Vec<String>,
    /// `CEIBA_CLIENT_IP_HEADER`: the header the operator's reverse proxy
    /// sets with the client address (D28). Already checked to be a valid
    /// header name.
    pub client_ip_header: Option<String>,
    /// `CEIBA_MAX_PASSWORD_CHECKS`: how many passwords may be checked at
    /// the same time. `None` keeps the adapter's default, one per core.
    pub max_password_checks: Option<NonZeroUsize>,
    /// `CEIBA_WEB_DIR`: the built web interface (`apps/web/dist`), served
    /// from the same origin as the API (D31). Unset, the server is only the
    /// API.
    pub web_dir: Option<PathBuf>,
    /// `CEIBA_METRICS_TOKEN`; unset or empty means the metrics route does
    /// not exist. Its Debug implementation hides the value (D65).
    pub metrics_token: Option<MetricsToken>,
    /// `CEIBA_BACKUP_DIR`: where the server leaves a backup of its database
    /// every day (E13-4, D68). Unset, it makes none.
    pub backup_dir: Option<PathBuf>,
    /// `CEIBA_BACKUP_KEEP`: how many daily backups are kept.
    pub backup_keep: NonZeroUsize,
    /// `CEIBA_ATTACHMENTS_MAX_MIB`: how many bytes the files of each
    /// organization may weigh together (E4-6, D82). `None` keeps the
    /// adapter's default.
    pub attachment_bytes_per_organization: Option<u64>,
    /// `CEIBA_MAX_OWNED_ORGANIZATIONS`: how many organizations a person may
    /// own to found one more (E18-1, D107); 0, nobody founds any. `None`
    /// keeps the adapter's default.
    pub max_owned_organizations: Option<u32>,
    /// The plugins of this installation (E11-1, D79): `CEIBA_PLUGINS`.
    /// Unset, all of them.
    pub plugins: InstalledPlugins,
    /// The GitHub plugin (E12, D74): `CEIBA_SECRET_KEY`, which seals the
    /// tokens and is never shown, and `CEIBA_GITHUB_SYNC_MINUTES`.
    pub github: GitHubSettings,
    /// Where the plugins ask: `CEIBA_GITHUB_API_URL`, for an Enterprise
    /// Server (E12, D74), and `CEIBA_AI_API_URL`, for a gateway that speaks
    /// like the API of Claude (E14, D76).
    pub outside: BuiltIn,
    /// The email plugin (E15, D75). `None` without `CEIBA_SMTP_URL`: no
    /// email is sent.
    pub mail: Option<MailConfig>,
}

/// A variable of the environment that stops the server at startup.
///
/// Its message names the variable and, except for the database URL, the
/// value that was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    MissingDatabaseUrl,
    /// The database URL is not a PostgreSQL one. The value is not kept: it
    /// may hold a password.
    UnsupportedDatabaseUrl,
    /// The metrics token is invalid. The value is not kept because it is a
    /// secret.
    InvalidMetricsToken,
    InvalidListen(String),
    InvalidInsecureCookies(String),
    InvalidAllowedOrigin(String),
    InvalidClientIpHeader(String),
    InvalidMaxPasswordChecks(String),
    InvalidBackupKeep(String),
    InvalidAttachmentsMax(String),
    InvalidMaxOwnedOrganizations(String),
    UnknownPlugin(String),
    /// The first needs the second, which is not in the list.
    PluginNeeds(&'static str, &'static str),
    /// The key is too short. The value is not kept because it is a secret.
    WeakSecretKey,
    InvalidAiApiUrl(String),
    InvalidGitHubApiUrl(String),
    InvalidGitHubSyncMinutes(String),
    /// The value is not kept: it may hold a password.
    InvalidSmtpUrl,
    /// The same: the password would travel in the clear.
    PasswordInTheClear,
    MissingMailFrom,
    InvalidMailFrom(String),
    MissingPublicUrl,
    InvalidPublicUrl(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingDatabaseUrl => write!(
                formatter,
                "{DATABASE_URL} is required: the URL of the PostgreSQL database \
                 (postgres://user:password@host:port/database)"
            ),
            Self::UnsupportedDatabaseUrl => write!(
                formatter,
                "{DATABASE_URL} must be a postgres:// or postgresql:// URL"
            ),
            Self::InvalidMetricsToken => write!(
                formatter,
                "{METRICS_TOKEN} must contain at least 32 visible ASCII characters, without spaces"
            ),
            Self::InvalidListen(value) => write!(
                formatter,
                "{LISTEN} must be a socket address such as {DEFAULT_LISTEN}, not {value:?}"
            ),
            Self::InvalidInsecureCookies(value) => write!(
                formatter,
                "{INSECURE_COOKIES} must be 1 (cookies without Secure, to develop \
                 without HTTPS) or 0, not {value:?}"
            ),
            Self::InvalidAllowedOrigin(value) => write!(
                formatter,
                "{ALLOWED_ORIGINS} must list origins such as https://ui.example:8443 \
                 (scheme, host and optional port, with no path), not {value:?}"
            ),
            Self::InvalidClientIpHeader(value) => write!(
                formatter,
                "{CLIENT_IP_HEADER} must be a valid HTTP header name such as \
                 X-Forwarded-For, not {value:?}"
            ),
            Self::InvalidMaxPasswordChecks(value) => write!(
                formatter,
                "{MAX_PASSWORD_CHECKS} must be a positive whole number, not {value:?}"
            ),
            Self::InvalidBackupKeep(value) => write!(
                formatter,
                "{BACKUP_KEEP} must be a positive whole number, not {value:?}"
            ),
            Self::InvalidAttachmentsMax(value) => write!(
                formatter,
                "{ATTACHMENTS_MAX_MIB} must be a positive whole number of MiB, not {value:?}"
            ),
            Self::InvalidMaxOwnedOrganizations(value) => write!(
                formatter,
                "{MAX_OWNED_ORGANIZATIONS} must be a whole number, 0 for none, not {value:?}"
            ),
            Self::UnknownPlugin(value) => {
                let known = Plugin::ALL.map(Plugin::id).join(",");
                write!(
                    formatter,
                    "{PLUGINS} must list plugins of Ceiba separated by commas ({known}), \
                     or be {NO_PLUGINS}, not {value:?}"
                )
            }
            Self::PluginNeeds(plugin, needed) => write!(
                formatter,
                "{PLUGINS} has {plugin}, which needs {needed}: add it"
            ),
            Self::WeakSecretKey => write!(
                formatter,
                "{SECRET_KEY} must contain at least 32 characters, from a random source \
                 (openssl rand -base64 32)"
            ),
            Self::InvalidAiApiUrl(value) => write!(
                formatter,
                "{AI_API_URL} must be the address of the API of Claude or of a gateway to it, \
                 such as https://ai.example.com, not {value:?}"
            ),
            Self::InvalidGitHubApiUrl(value) => write!(
                formatter,
                "{GITHUB_API_URL} must be the address of the API of GitHub, such as \
                 https://github.example.com/api, not {value:?}"
            ),
            Self::InvalidGitHubSyncMinutes(value) => write!(
                formatter,
                "{GITHUB_SYNC_MINUTES} must be a whole number of minutes from 1 to 1440, \
                 not {value:?}"
            ),
            Self::InvalidSmtpUrl => write!(
                formatter,
                "{SMTP_URL} must be smtps://user:password@host or \
                 smtp://user:password@host:587, with what is not a letter or a number \
                 of the user and the password written with % (@ is %40)"
            ),
            Self::PasswordInTheClear => write!(
                formatter,
                "{SMTP_URL} cannot have a user and a password with ?tls=none: they \
                 would travel unencrypted"
            ),
            Self::MissingMailFrom => write!(
                formatter,
                "{MAIL_FROM} is required with {SMTP_URL}: who the emails are from, \
                 such as Ceiba <ceiba@example.com>"
            ),
            Self::InvalidMailFrom(value) => write!(
                formatter,
                "{MAIL_FROM} must be an email address, such as \
                 Ceiba <ceiba@example.com>, not {value:?}"
            ),
            Self::MissingPublicUrl => write!(
                formatter,
                "{PUBLIC_URL} is required with {SMTP_URL}: where people open Ceiba, \
                 for the links of the emails, such as https://ceiba.example.com"
            ),
            Self::InvalidPublicUrl(value) => write!(
                formatter,
                "{PUBLIC_URL} must be where people open Ceiba, such as \
                 https://ceiba.example.com (scheme, host and optional port, with no \
                 path), not {value:?}"
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

/// What `CEIBA_PLUGINS` says for none, since the empty text is unset.
const NO_PLUGINS: &str = "none";

/// The plugins of a list such as `notifications,github`, or of `none`.
fn plugins_from(list: &str) -> Result<InstalledPlugins, ConfigError> {
    let mut plugins = Vec::new();
    if list.trim() != NO_PLUGINS {
        let names = list.split(',').map(str::trim);
        for name in names.filter(|name| !name.is_empty()) {
            let plugin = Plugin::from_id(name);
            plugins.push(plugin.ok_or_else(|| ConfigError::UnknownPlugin(name.to_owned()))?);
        }
        if plugins.is_empty() {
            return Err(ConfigError::UnknownPlugin(list.to_owned()));
        }
    }
    InstalledPlugins::only(plugins)
        .map_err(|missing| ConfigError::PluginNeeds(missing.plugin.id(), missing.needed.id()))
}

/// Whether `text` is a serialized origin (RFC 6454): `http` or `https`, a
/// host and an optional port, and nothing else. A browser sends exactly
/// that in `Origin`, so an entry with a path or a user would never match
/// and would only hide a mistake in the configuration.
fn is_origin(text: &str) -> bool {
    let Some((scheme, authority)) = text.split_once("://") else {
        return false;
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return false;
    }
    // A bracketed IPv6 host may hold colons; the port follows the bracket.
    let (host, port) = match authority.strip_prefix('[') {
        Some(rest) => match rest.split_once(']') {
            Some((address, after)) => match after {
                "" => (address, None),
                _ => match after.strip_prefix(':') {
                    Some(port) => (address, Some(port)),
                    None => return false,
                },
            },
            None => return false,
        },
        None => match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    let host_ok = if authority.starts_with('[') {
        host.parse::<std::net::Ipv6Addr>().is_ok()
    } else {
        !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    };
    let port_ok = port.is_none_or(|port| port.parse::<u16>().is_ok());
    host_ok && port_ok
}

/// Reads the configuration through `vars`, which looks a variable up by
/// name (the process environment in `main`, a map in the tests).
///
/// An optional variable set to the empty text counts as unset, as
/// `VAR=` in an environment file usually means.
pub fn config_from(vars: impl Fn(&str) -> Option<String>) -> Result<ServerConfig, ConfigError> {
    let var = |name: &str| vars(name).filter(|value| !value.is_empty());

    let database_url = var(DATABASE_URL).ok_or(ConfigError::MissingDatabaseUrl)?;
    if !(database_url.starts_with("postgres://") || database_url.starts_with("postgresql://")) {
        return Err(ConfigError::UnsupportedDatabaseUrl);
    }

    let listen = var(LISTEN).unwrap_or_else(|| DEFAULT_LISTEN.to_owned());
    let listen = listen
        .parse()
        .map_err(|_| ConfigError::InvalidListen(listen))?;

    let secure_cookies = match var(INSECURE_COOKIES).as_deref() {
        None | Some("0") => true,
        Some("1") => false,
        Some(other) => return Err(ConfigError::InvalidInsecureCookies(other.to_owned())),
    };

    let allowed_origins = var(ALLOWED_ORIGINS)
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|origin| !origin.is_empty())
                .map(|origin| {
                    if is_origin(origin) {
                        Ok(origin.to_owned())
                    } else {
                        Err(ConfigError::InvalidAllowedOrigin(origin.to_owned()))
                    }
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?
        .unwrap_or_default();

    // The adapter drops a name it cannot parse and falls back to the
    // connection's address without a word; here it stops the server.
    let client_ip_header = match var(CLIENT_IP_HEADER) {
        None => None,
        Some(value) => match HeaderName::try_from(value.as_str()) {
            Ok(_) => Some(value),
            Err(_) => return Err(ConfigError::InvalidClientIpHeader(value)),
        },
    };

    let plugins = match var(PLUGINS) {
        None => InstalledPlugins::default(),
        Some(list) => plugins_from(&list)?,
    };

    let max_password_checks = match var(MAX_PASSWORD_CHECKS) {
        None => None,
        Some(value) => match value.parse::<NonZeroUsize>() {
            Ok(checks) => Some(checks),
            Err(_) => return Err(ConfigError::InvalidMaxPasswordChecks(value)),
        },
    };

    let backup_keep = match var(BACKUP_KEEP) {
        None => DEFAULT_BACKUP_KEEP,
        Some(value) => value
            .parse()
            .map_err(|_| ConfigError::InvalidBackupKeep(value))?,
    };

    let max_owned_organizations = match var(MAX_OWNED_ORGANIZATIONS) {
        None => None,
        Some(value) => match value.parse() {
            Ok(most) => Some(most),
            Err(_) => return Err(ConfigError::InvalidMaxOwnedOrganizations(value)),
        },
    };

    let attachment_bytes_per_organization = match var(ATTACHMENTS_MAX_MIB) {
        None => None,
        Some(value) => match value.parse::<u64>().map(|mib| mib.checked_mul(1024 * 1024)) {
            Ok(Some(bytes)) if bytes > 0 => Some(bytes),
            _ => return Err(ConfigError::InvalidAttachmentsMax(value)),
        },
    };

    let metrics_token = var(METRICS_TOKEN)
        .map(|value| MetricsToken::new(value).map_err(|_| ConfigError::InvalidMetricsToken))
        .transpose()?;

    let github = GitHubSettings {
        vault: match var(SECRET_KEY) {
            None => SecretVault::default(),
            Some(value) => SecretVault::with_key(&value).map_err(|_| ConfigError::WeakSecretKey)?,
        },
        every: match var(GITHUB_SYNC_MINUTES) {
            None => DEFAULT_GITHUB_SYNC,
            Some(value) => match value.parse::<u64>() {
                Ok(minutes @ 1..=1440) => Duration::from_secs(minutes * 60),
                _ => return Err(ConfigError::InvalidGitHubSyncMinutes(value)),
            },
        },
    };

    let outside = BuiltIn {
        github: match var(GITHUB_API_URL) {
            None => GitHubApi::default(),
            Some(value) => {
                GitHubApi::at(&value).map_err(|_| ConfigError::InvalidGitHubApiUrl(value))?
            }
        },
        ai: match var(AI_API_URL) {
            None => AiProviders::default(),
            Some(value) => AiProviders::default()
                .with(Provider::Claude, &value)
                .map_err(|_| ConfigError::InvalidAiApiUrl(value))?,
        },
    };

    let mail = match var(SMTP_URL) {
        None => None,
        Some(url) => {
            let from = var(MAIL_FROM).ok_or(ConfigError::MissingMailFrom)?;
            let public_url = var(PUBLIC_URL).ok_or(ConfigError::MissingPublicUrl)?;
            let origin = public_url.strip_suffix('/').unwrap_or(&public_url);
            if !is_origin(origin) {
                return Err(ConfigError::InvalidPublicUrl(public_url));
            }
            let mailer = SmtpMailer::new(&url, &from).map_err(|error| match error {
                InvalidMailSettings::Url => ConfigError::InvalidSmtpUrl,
                InvalidMailSettings::PasswordInTheClear => ConfigError::PasswordInTheClear,
                InvalidMailSettings::From => ConfigError::InvalidMailFrom(from),
            })?;
            Some(MailConfig {
                mailer,
                public_url: origin.to_owned(),
            })
        }
    };

    Ok(ServerConfig {
        database_url: DatabaseUrl(database_url),
        listen,
        secure_cookies,
        allowed_origins,
        client_ip_header,
        max_password_checks,
        metrics_token,
        // Whether it holds an interface is checked when the server starts.
        web_dir: var(WEB_DIR).map(PathBuf::from),
        backup_dir: var(BACKUP_DIR).map(PathBuf::from),
        backup_keep,
        attachment_bytes_per_organization,
        max_owned_organizations,
        plugins,
        github,
        outside,
        mail,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::HashMap;

    use ceiba_github::application::ports::TokenVault as _;

    use super::*;

    const URL: &str = "postgres://ceiba:secret@db:5432/ceiba";

    fn parse(pairs: &[(&str, &str)]) -> Result<ServerConfig, ConfigError> {
        let vars: HashMap<String, String> = pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        config_from(|name| vars.get(name).cloned())
    }

    fn with_url(pairs: &[(&str, &str)]) -> Result<ServerConfig, ConfigError> {
        let mut all = vec![(DATABASE_URL, URL)];
        all.extend_from_slice(pairs);
        parse(&all)
    }

    #[test]
    fn only_the_database_url_is_required_and_the_rest_has_defaults() {
        let config = with_url(&[]).unwrap();
        assert_eq!(config.database_url.expose(), URL);
        assert_eq!(config.listen, "127.0.0.1:8080".parse().unwrap());
        assert!(config.secure_cookies);
        assert!(config.allowed_origins.is_empty());
        assert_eq!(config.client_ip_header, None);
        assert_eq!(config.max_password_checks, None);
        assert_eq!(config.web_dir, None);
        assert_eq!(config.metrics_token, None);
        assert_eq!(config.backup_dir, None);
        assert_eq!(config.backup_keep.get(), 7);
    }

    #[test]
    fn the_plugins_are_all_or_those_listed() {
        let plugins = |list| {
            with_url(&[(PLUGINS, list)])
                .map(|config| config.plugins.iter().map(Plugin::id).collect::<Vec<_>>())
        };
        let all = ["notifications", "email", "github", "mcp", "ai"];
        assert_eq!(plugins(""), Ok(all.to_vec()));
        assert_eq!(plugins("none"), Ok(Vec::new()));
        assert_eq!(
            plugins(" github, notifications,"),
            Ok(vec!["notifications", "github"])
        );
        // A list of nothing is a mistake, not an installation without plugins.
        for wrong in ["slack", "github,none", ",", " "] {
            let error = plugins(wrong).unwrap_err();
            assert!(matches!(error, ConfigError::UnknownPlugin(_)), "{wrong:?}");
            assert!(
                error
                    .to_string()
                    .contains("notifications,email,github,mcp,ai")
            );
        }
        let error = plugins("email").unwrap_err();
        assert_eq!(error, ConfigError::PluginNeeds("email", "notifications"));
        assert!(error.to_string().contains(PLUGINS));
    }

    #[test]
    fn the_daily_backups_have_a_directory_and_a_number_to_keep() {
        let config = with_url(&[(BACKUP_DIR, "/backups"), (BACKUP_KEEP, "30")]).unwrap();
        assert_eq!(config.backup_dir, Some(PathBuf::from("/backups")));
        assert_eq!(config.backup_keep.get(), 30);
        for value in ["0", "-1", "all"] {
            let error = with_url(&[(BACKUP_KEEP, value)]).unwrap_err();
            assert_eq!(error, ConfigError::InvalidBackupKeep(value.to_owned()));
            assert!(error.to_string().contains(BACKUP_KEEP));
        }
    }

    #[test]
    fn the_files_of_an_organization_have_a_limit() {
        assert_eq!(
            with_url(&[]).unwrap().attachment_bytes_per_organization,
            None
        );
        let config = with_url(&[(ATTACHMENTS_MAX_MIB, "5")]).unwrap();
        assert_eq!(
            config.attachment_bytes_per_organization,
            Some(5 * 1024 * 1024)
        );
        for value in ["0", "-1", "all", "18446744073709551615"] {
            let error = with_url(&[(ATTACHMENTS_MAX_MIB, value)]).unwrap_err();
            assert_eq!(error, ConfigError::InvalidAttachmentsMax(value.to_owned()));
            assert!(error.to_string().contains(ATTACHMENTS_MAX_MIB));
        }
    }

    #[test]
    fn a_person_owns_a_limited_number_of_organizations() {
        assert_eq!(with_url(&[]).unwrap().max_owned_organizations, None);
        for (value, expected) in [("0", 0), ("20", 20)] {
            let config = with_url(&[(MAX_OWNED_ORGANIZATIONS, value)]).unwrap();
            assert_eq!(config.max_owned_organizations, Some(expected));
            assert_eq!(
                crate::http_config(&config).max_owned_organizations,
                expected
            );
        }
        for value in ["-1", "all", "4294967296"] {
            let error = with_url(&[(MAX_OWNED_ORGANIZATIONS, value)]).unwrap_err();
            let expected = ConfigError::InvalidMaxOwnedOrganizations(value.to_owned());
            assert_eq!(error, expected);
            assert!(error.to_string().contains(MAX_OWNED_ORGANIZATIONS));
        }
    }

    #[test]
    fn github_has_a_key_never_shown_an_address_and_a_pace() {
        let config = with_url(&[]).unwrap();
        assert!(!config.github.vault.has_key());
        assert_eq!(config.github.every, Duration::from_secs(300));

        let key = "clave-de-prueba-0123456789abcdef";
        let config = with_url(&[
            (SECRET_KEY, key),
            (GITHUB_API_URL, "https://github.example.com/api"),
            (GITHUB_SYNC_MINUTES, "30"),
        ])
        .unwrap();
        assert!(config.github.vault.has_key());
        assert_eq!(config.github.every, Duration::from_secs(1800));
        let shown = format!("{config:?}");
        assert!(shown.contains("https://github.example.com/api/graphql"));
        assert!(!shown.contains(key));

        let error = with_url(&[(SECRET_KEY, &key[1..])]).unwrap_err();
        assert_eq!(error, ConfigError::WeakSecretKey);
        assert!(error.to_string().contains(SECRET_KEY));
        assert!(!error.to_string().contains(&key[1..]));
        let error = with_url(&[(GITHUB_API_URL, "github.example.com")]).unwrap_err();
        assert!(error.to_string().contains(GITHUB_API_URL));
        for value in ["0", "1441", "5m"] {
            let error = with_url(&[(GITHUB_SYNC_MINUTES, value)]).unwrap_err();
            assert_eq!(
                error,
                ConfigError::InvalidGitHubSyncMinutes(value.to_owned())
            );
            assert!(error.to_string().contains(GITHUB_SYNC_MINUTES));
        }
    }

    #[test]
    fn ai_asks_claude_unless_told_where() {
        let shown = format!("{:?}", with_url(&[]).unwrap().outside.ai);
        assert!(shown.contains("https://api.anthropic.com"));
        let config = with_url(&[(AI_API_URL, "http://localhost:9000/")]).unwrap();
        assert!(format!("{:?}", config.outside.ai).contains("\"http://localhost:9000\""));
        let error = with_url(&[(AI_API_URL, "ai.example.com")]).unwrap_err();
        assert!(error.to_string().contains(AI_API_URL));
    }

    #[test]
    fn email_needs_who_it_is_from_and_where_ceiba_is_and_never_shows_the_password() {
        assert!(with_url(&[]).unwrap().mail.is_none());
        // Without a mail server the others mean nothing yet.
        assert!(with_url(&[(MAIL_FROM, "x")]).unwrap().mail.is_none());

        let smtp = (SMTP_URL, "smtps://ceiba:clave-secreta@mail.example.com");
        let from = (MAIL_FROM, "Ceiba <ceiba@example.com>");
        let public = (PUBLIC_URL, "https://ceiba.example.com/");
        let config = with_url(&[smtp, from, public]).unwrap();
        assert!(!format!("{config:?}").contains("clave-secreta"));
        assert_eq!(config.mail.unwrap().public_url, "https://ceiba.example.com");

        let error = |pairs: &[(&str, &str)]| with_url(pairs).unwrap_err();
        assert_eq!(error(&[smtp, public]), ConfigError::MissingMailFrom);
        assert_eq!(error(&[smtp, from]), ConfigError::MissingPublicUrl);
        let refused = error(&[smtp, (MAIL_FROM, "Ceiba"), public]);
        assert_eq!(refused, ConfigError::InvalidMailFrom("Ceiba".to_owned()));
        let refused = error(&[smtp, from, (PUBLIC_URL, "https://example.com/ceiba")]);
        assert!(refused.to_string().contains(PUBLIC_URL));
        for (url, expected) in [
            (
                "smtp://ceiba:clave-secreta@mail?tls=none",
                ConfigError::PasswordInTheClear,
            ),
            ("ceiba:clave-secreta@mail", ConfigError::InvalidSmtpUrl),
        ] {
            let refused = error(&[(SMTP_URL, url), from, public]);
            assert_eq!(refused, expected);
            assert!(refused.to_string().contains(SMTP_URL));
            assert!(!refused.to_string().contains("clave-secreta"));
        }
    }

    #[test]
    fn the_web_interface_is_optional() {
        let config = with_url(&[(WEB_DIR, "/srv/ceiba/web")]).unwrap();
        assert_eq!(config.web_dir, Some(PathBuf::from("/srv/ceiba/web")));
        assert_eq!(with_url(&[(WEB_DIR, "")]).unwrap().web_dir, None);
    }

    #[test]
    fn the_database_url_is_required() {
        assert_eq!(parse(&[]).err(), Some(ConfigError::MissingDatabaseUrl));
        assert_eq!(
            parse(&[(DATABASE_URL, "")]).err(),
            Some(ConfigError::MissingDatabaseUrl)
        );
    }

    #[test]
    fn metrics_token_is_optional_validated_and_never_shown() {
        assert_eq!(with_url(&[]).unwrap().metrics_token, None);
        assert_eq!(
            with_url(&[(METRICS_TOKEN, "")]).unwrap().metrics_token,
            None
        );

        let value = "metricas-de-prueba-0123456789abcdef";
        let config = with_url(&[(METRICS_TOKEN, value)]).unwrap();
        assert_eq!(
            config.metrics_token,
            Some(MetricsToken::new(value).unwrap())
        );
        assert!(!format!("{config:?}").contains(value));

        let invalid = "x".repeat(31);
        let error = with_url(&[(METRICS_TOKEN, &invalid)]).unwrap_err();
        assert_eq!(error, ConfigError::InvalidMetricsToken);
        assert!(error.to_string().contains(METRICS_TOKEN));
        assert!(!error.to_string().contains(&invalid));
    }

    #[test]
    fn the_database_url_must_be_postgres_and_is_never_shown() {
        assert!(parse(&[(DATABASE_URL, "postgresql://db/ceiba")]).is_ok());
        let error = parse(&[(DATABASE_URL, "mysql://root:secret@db/ceiba")]).unwrap_err();
        assert_eq!(error, ConfigError::UnsupportedDatabaseUrl);
        assert!(!error.to_string().contains("secret"));
    }

    #[test]
    fn the_debug_output_hides_the_database_url() {
        let config = with_url(&[]).unwrap();
        assert!(!format!("{config:?}").contains("secret"));
    }

    #[test]
    fn listen_takes_any_socket_address() {
        let config = with_url(&[(LISTEN, "0.0.0.0:80")]).unwrap();
        assert_eq!(config.listen, "0.0.0.0:80".parse().unwrap());
        let config = with_url(&[(LISTEN, "[::1]:9000")]).unwrap();
        assert_eq!(config.listen, "[::1]:9000".parse().unwrap());
    }

    #[test]
    fn listen_refuses_what_is_not_a_socket_address() {
        for value in ["localhost:8080", "8080", "127.0.0.1", "127.0.0.1:99999"] {
            assert_eq!(
                with_url(&[(LISTEN, value)]).err(),
                Some(ConfigError::InvalidListen(value.to_owned()))
            );
        }
    }

    #[test]
    fn insecure_cookies_only_with_1() {
        assert!(!with_url(&[(INSECURE_COOKIES, "1")]).unwrap().secure_cookies);
        assert!(with_url(&[(INSECURE_COOKIES, "0")]).unwrap().secure_cookies);
        assert!(with_url(&[(INSECURE_COOKIES, "")]).unwrap().secure_cookies);
    }

    #[test]
    fn insecure_cookies_refuses_anything_else() {
        for value in ["true", "yes", "2", " 1"] {
            assert_eq!(
                with_url(&[(INSECURE_COOKIES, value)]).err(),
                Some(ConfigError::InvalidInsecureCookies(value.to_owned()))
            );
        }
    }

    #[test]
    fn allowed_origins_are_split_trimmed_and_empty_entries_ignored() {
        let config = with_url(&[(
            ALLOWED_ORIGINS,
            " http://localhost:3000 ,,https://ui.example:8443, ",
        )])
        .unwrap();
        assert_eq!(
            config.allowed_origins,
            ["http://localhost:3000", "https://ui.example:8443"]
        );
        let config = with_url(&[(ALLOWED_ORIGINS, " , ")]).unwrap();
        assert!(config.allowed_origins.is_empty());
    }

    #[test]
    fn allowed_origins_refuse_what_is_not_an_origin() {
        for value in [
            "https://ui.example/app",
            "https://ui.example/",
            "https://ui.example?x=1",
            "https://ui.example#top",
            "https://user@ui.example",
            "ftp://ui.example",
            "ui.example",
            "https://",
            "https://ui.example:",
            "https://ui.example:port",
            "https://ui example",
            "null",
        ] {
            assert_eq!(
                with_url(&[(ALLOWED_ORIGINS, &format!("http://localhost:3000, {value}"))]).err(),
                Some(ConfigError::InvalidAllowedOrigin(value.to_owned())),
                "{value:?} is not an origin"
            );
        }
    }

    #[test]
    fn allowed_origins_take_ipv6_and_ports() {
        let config =
            with_url(&[(ALLOWED_ORIGINS, "http://[::1]:3000,HTTPS://UI.example")]).unwrap();
        assert_eq!(
            config.allowed_origins,
            ["http://[::1]:3000", "HTTPS://UI.example"]
        );
    }

    #[test]
    fn client_ip_header_takes_a_valid_header_name() {
        let config = with_url(&[(CLIENT_IP_HEADER, "X-Forwarded-For")]).unwrap();
        assert_eq!(config.client_ip_header.as_deref(), Some("X-Forwarded-For"));
    }

    #[test]
    fn client_ip_header_refuses_an_invalid_header_name() {
        for value in ["X Forwarded For", "X-Forwarded-For:", "Ñ"] {
            assert_eq!(
                with_url(&[(CLIENT_IP_HEADER, value)]).err(),
                Some(ConfigError::InvalidClientIpHeader(value.to_owned()))
            );
        }
    }

    #[test]
    fn max_password_checks_takes_a_positive_number() {
        let config = with_url(&[(MAX_PASSWORD_CHECKS, "4")]).unwrap();
        assert_eq!(config.max_password_checks, NonZeroUsize::new(4));
    }

    #[test]
    fn max_password_checks_refuses_zero_and_garbage() {
        for value in ["0", "-1", "four", "1.5"] {
            assert_eq!(
                with_url(&[(MAX_PASSWORD_CHECKS, value)]).err(),
                Some(ConfigError::InvalidMaxPasswordChecks(value.to_owned()))
            );
        }
    }

    #[test]
    fn every_message_names_its_variable() {
        let cases = [
            (parse(&[]), DATABASE_URL),
            (with_url(&[(LISTEN, "x")]), LISTEN),
            (with_url(&[(INSECURE_COOKIES, "x")]), INSECURE_COOKIES),
            (with_url(&[(CLIENT_IP_HEADER, "a b")]), CLIENT_IP_HEADER),
            (with_url(&[(MAX_PASSWORD_CHECKS, "0")]), MAX_PASSWORD_CHECKS),
        ];
        for (result, variable) in cases {
            assert!(result.unwrap_err().to_string().contains(variable));
        }
    }
}
