//! Acceptance tests (BDD): only the programs that Ceiba signed are used
//! (E11-6). They are published in a folder, with a key made here.
//!
//! The other feature of this folder needs the real programs, and runs in
//! `apps/plugins`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use ceiba_github::application::ports::{GitHub, GitHubError};
use ceiba_github::domain::{AccessToken, RepositoryName};
use ceiba_plugin_programs::{
    PROGRAM_LIMIT, PluginStore, ProgramGitHub, ProgramKey, Source, sign, system,
};
use ceiba_plugins::application::ports::{DownloadError, PluginPrograms};
use ceiba_plugins::domain::Plugin;
use cucumber::{World, given, then, when};
use tempfile::TempDir;

/// Where the programs are published.
struct Release {
    folder: TempDir,
    private: Vec<u8>,
    public: ProgramKey,
}

impl Release {
    fn new() -> Self {
        let (private, public) = sign::new_key().unwrap();
        Self {
            folder: tempfile::tempdir().unwrap(),
            private,
            public,
        }
    }

    fn program(&self, plugin: &str) -> PathBuf {
        let name = format!(
            "ceiba-plugin-{plugin}-{}{}",
            system(),
            std::env::consts::EXE_SUFFIX
        );
        self.folder.path().join(name)
    }

    fn signature(&self, plugin: &str) -> PathBuf {
        let mut path = self.program(plugin).into_os_string();
        path.push(".sig");
        path.into()
    }

    /// Writes the signature of what is published for `plugin`, as if it were
    /// of those.
    fn sign(&self, plugin: &str, private: &[u8], signed: &str, version: &str, system: &str) {
        let program = fs::read(self.program(plugin)).unwrap();
        let signature = sign::sign(private, signed, version, system, &program).unwrap();
        fs::write(self.signature(plugin), signature).unwrap();
    }

    fn publish(&self, plugin: &str, version: &str) {
        let program = format!("the {plugin} program of {version}");
        fs::write(self.program(plugin), program).unwrap();
        self.sign(plugin, &self.private, plugin, version, &system());
    }

    fn source(&self) -> Source {
        Source::at(&format!("file://{}", self.folder.path().display())).unwrap()
    }
}

#[derive(World)]
#[world(init = Self::new)]
struct ProgramsWorld {
    release: Release,
    computer: TempDir,
    version: String,
    has_key: bool,
    downloaded: Option<Result<(), DownloadError>>,
}

impl std::fmt::Debug for ProgramsWorld {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ProgramsWorld")
    }
}

impl ProgramsWorld {
    fn new() -> Self {
        Self {
            release: Release::new(),
            computer: tempfile::tempdir().unwrap(),
            version: String::new(),
            has_key: true,
            downloaded: None,
        }
    }

    fn folder(&self) -> PathBuf {
        self.computer.path().join("plugins")
    }

    /// The store of the application as it is now.
    fn store(&self) -> PluginStore {
        let key = self.has_key.then_some(self.release.public);
        PluginStore::new(self.folder(), self.release.source(), key, &self.version)
    }
}

fn plugin(id: &str) -> Plugin {
    Plugin::from_id(id).unwrap()
}

/// Everything inside `folder`; nothing if it is not there.
fn inside(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.collect();
    names.sort();
    names
}

#[given(expr = "la aplicación en la versión {string}")]
fn application(world: &mut ProgramsWorld, version: String) {
    world.version = version;
}

#[given(expr = "que Ceiba publicó el programa de {string} para la versión {string}")]
fn published(world: &mut ProgramsWorld, id: String, version: String) {
    world.release.publish(&id, &version);
}

#[given("que lo publicado tiene un byte cambiado")]
fn a_byte_changed(world: &mut ProgramsWorld) {
    let program = world.release.program("github");
    let mut bytes = fs::read(&program).unwrap();
    bytes[0] ^= 1;
    fs::write(program, bytes).unwrap();
}

#[given("que lo publicado no trae firma válida")]
fn no_signature(world: &mut ProgramsWorld) {
    fs::write(world.release.signature("github"), "not a signature").unwrap();
}

#[given("que lo publicado lo firmó otra clave")]
fn another_key(world: &mut ProgramsWorld) {
    let (private, _) = sign::new_key().unwrap();
    let release = &world.release;
    release.sign("github", &private, "github", &world.version, &system());
}

#[given(expr = "que lo publicado se firmó para el plugin {string}")]
fn for_another_plugin(world: &mut ProgramsWorld, id: String) {
    let release = &world.release;
    release.sign("github", &release.private, &id, &world.version, &system());
}

#[given(expr = "que lo publicado se firmó para la versión {string}")]
fn for_another_version(world: &mut ProgramsWorld, version: String) {
    let release = &world.release;
    release.sign("github", &release.private, "github", &version, &system());
}

#[given("que lo publicado se firmó para otro sistema")]
fn for_another_system(world: &mut ProgramsWorld) {
    let release = &world.release;
    release.sign(
        "github",
        &release.private,
        "github",
        &world.version,
        "plan9-mips",
    );
}

#[given("que lo publicado no está")]
fn not_published(world: &mut ProgramsWorld) {
    fs::remove_file(world.release.program("github")).unwrap();
    fs::remove_file(world.release.signature("github")).unwrap();
}

#[given("que lo publicado pesa más de lo admitido")]
fn too_big(world: &mut ProgramsWorld) {
    let program = world.release.program("github");
    // A sparse file: it takes no room.
    let file = fs::File::create(program).unwrap();
    file.set_len(PROGRAM_LIMIT + 1).unwrap();
}

#[given("que la aplicación no lleva la clave de Ceiba")]
fn without_a_key(world: &mut ProgramsWorld) {
    world.has_key = false;
}

#[when(expr = "se descarga el programa de {string}")]
async fn download(world: &mut ProgramsWorld, id: String) {
    world.downloaded = Some(world.store().download(plugin(&id)).await);
}

#[when(expr = "alguien cambia el programa de {string} en el equipo")]
fn changed_here(world: &mut ProgramsWorld, id: String) {
    let name = format!("ceiba-plugin-{id}{}", std::env::consts::EXE_SUFFIX);
    let program = world.folder().join(&world.version).join(name);
    fs::write(program, "another program").unwrap();
}

#[when(expr = "la aplicación se actualiza a la versión {string}")]
fn updated(world: &mut ProgramsWorld, version: String) {
    world.version = version;
}

#[when(expr = "se quita el programa de {string}")]
async fn removed(world: &mut ProgramsWorld, id: String) {
    world.store().remove(plugin(&id)).await.unwrap();
}

#[then(expr = "el programa de {string} está en el equipo")]
async fn is_here(world: &mut ProgramsWorld, id: String) {
    assert_eq!(world.downloaded, Some(Ok(())));
    assert!(world.store().is_here(plugin(&id)).await);
}

#[then(expr = "el programa de {string} no está en el equipo")]
async fn is_not_here(world: &mut ProgramsWorld, id: String) {
    assert!(!world.store().is_here(plugin(&id)).await);
}

#[then(expr = "preguntarle algo a {string} falla porque falta su programa")]
async fn missing_its_program(world: &mut ProgramsWorld, id: String) {
    assert_eq!(id, "github");
    let repository = RepositoryName::parse("taller/tienda").unwrap();
    let token = AccessToken::new("token").unwrap();
    let github = ProgramGitHub::new(world.store());
    let answer = github.find(&repository, &token).await;
    assert_eq!(answer, Err(GitHubError::NotDownloaded));
}

#[then("se rechaza porque no es de fiar")]
fn not_trusted(world: &mut ProgramsWorld) {
    assert_eq!(world.downloaded, Some(Err(DownloadError::NotTrusted)));
}

#[then("se rechaza porque no se pudo descargar")]
fn unreachable(world: &mut ProgramsWorld) {
    let downloaded = &world.downloaded;
    assert!(
        matches!(downloaded, Some(Err(DownloadError::Unreachable(_)))),
        "{downloaded:?}"
    );
}

#[then("no queda nada en la carpeta de los plugins")]
fn nothing_left(world: &mut ProgramsWorld) {
    assert_eq!(inside(&world.folder()), Vec::<String>::new());
}

#[then(expr = "en la carpeta de los plugins solo queda la versión {string}")]
fn only_that_version(world: &mut ProgramsWorld, version: String) {
    assert_eq!(inside(&world.folder()), [version]);
}

#[tokio::main]
async fn main() {
    ProgramsWorld::cucumber()
        // A step without a definition is a failure, not a silent skip.
        .fail_on_skipped()
        .run_and_exit(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/features/E11-6-solo-programas-de-ceiba.feature"
        ))
        .await;
}
