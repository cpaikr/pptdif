//! `pptdif upgrade` as an external process: a copied test executable, posing as
//! an older release archive build, upgrades itself from a local release origin.
//! What can go wrong with an upgrade is `dif-cli`'s and tested there.
//!
//! The origin and the pose (`PPTDIF_RELEASE_ORIGIN`,
//! `PPTDIF_FIXTURE_ARCHIVE_TARGET`, `PPTDIF_FIXTURE_VERSION`) are honored by
//! debug builds only, so these tests run only in debug builds.
#![cfg(debug_assertions)]

mod common;

use std::env::consts::EXE_SUFFIX;
use std::io::{Cursor, Write as _};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest as _, Sha256};

use common::{DEAD_PROXY, Origin, TARGET};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const OLDER: &str = "0.0.0";

/// A release origin and a copied pptdif in a folder of its own.
struct Fixture {
    origin: Origin,
    directory: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        std::fs::copy(env!("CARGO_BIN_EXE_pptdif"), directory.path().join(format!("pptdif{EXE_SUFFIX}"))).unwrap();
        Self { origin: Origin::start(), directory }
    }

    fn executable(&self) -> PathBuf {
        self.directory.path().join(format!("pptdif{EXE_SUFFIX}"))
    }

    fn installed(&self) -> Vec<u8> {
        std::fs::read(self.executable()).unwrap()
    }

    /// Publishes this version with an archive that holds `executable`.
    fn publish(&self, executable: &[u8]) {
        let name = format!("pptdif-v{CURRENT}-{TARGET}");
        let archive = archive(&name, executable);
        self.origin.publish(CURRENT, &sha256_hex(&archive));
        self.origin.put(&format!("/cpaikr/pptdif/releases/download/v{CURRENT}/{name}.zip"), archive);
    }

    /// Runs the copied pptdif posing as `version` of a release archive build,
    /// or as a source build when `version` is `None`.
    fn run(&self, version: Option<&str>, args: &[&str]) -> Output {
        let mut command = Command::new(self.executable());
        command
            .args(args)
            .current_dir(self.directory.path())
            .env("PPTDIF_RELEASE_ORIGIN", &self.origin.address)
            .env("PPTDIF_CACHE_DIR", self.directory.path().join("cache"))
            .env("PPTDIF_NO_UPDATE_CHECK", "1")
            .env(DEAD_PROXY.0, DEAD_PROXY.1)
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .env_remove("PPTDIF_FIXTURE_ARCHIVE_TARGET")
            .env_remove("PPTDIF_FIXTURE_VERSION");
        if let Some(version) = version {
            command.env("PPTDIF_FIXTURE_ARCHIVE_TARGET", TARGET).env("PPTDIF_FIXTURE_VERSION", version);
        }
        // Linux refuses to run a file while another test's child, forked as it
        // was being copied, still holds it open for writing (ETXTBSY); that
        // clears within moments.
        for _ in 0..50 {
            match command.output() {
                Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                result => return result.unwrap(),
            }
        }
        command.output().unwrap()
    }

    /// The files upgrades leave beside the executable, but for the lock.
    fn leftovers(&self) -> Vec<String> {
        let kept = [format!("pptdif{EXE_SUFFIX}"), ".pptdif-upgrade.lock".to_owned()];
        let entries = std::fs::read_dir(self.directory.path()).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        names.filter(|name| !kept.contains(name)).collect()
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes).iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

/// The files the release workflow packs, as its Package step lists and checks
/// them.
fn packed_files() -> Vec<&'static str> {
    let workflow = include_str!("../../../.github/workflows/release.yml");
    let files = workflow.lines().find_map(|line| line.trim().strip_prefix("files=(")?.strip_suffix(')'));
    files.expect("the Package step lists its files").split_whitespace().collect()
}

/// A release archive as the workflow packs it.
fn archive(root: &str, executable: &[u8]) -> Vec<u8> {
    let options = zip::write::SimpleFileOptions::default();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer.add_directory(format!("{root}/"), options).unwrap();
    for name in packed_files() {
        writer.start_file(format!("{root}/{name}"), options).unwrap();
        writer.write_all(if name == "pptdif.exe" { executable } else { b"document" }).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// The test executable with bytes appended, which still runs and reports this
/// version but is distinguishable from the installed copy.
fn new_executable() -> Vec<u8> {
    let mut bytes = std::fs::read(env!("CARGO_BIN_EXE_pptdif")).unwrap();
    bytes.extend_from_slice(b"pptdif-upgrade-fixture");
    bytes
}

fn envelope(output: &Output, ok: bool) -> Value {
    assert_eq!(output.status.success(), ok, "{}", String::from_utf8_lossy(&output.stdout));
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let value: Value = serde_json::from_slice(&output.stdout).expect("one JSON envelope");
    assert_eq!((&value["ok"], &value["command"]), (&Value::Bool(ok), &Value::from("upgrade")));
    value
}

/// pptdif 0.0.2 to 0.0.18 upgrade only to an archive of exactly these files.
#[test]
fn the_release_workflow_packs_what_released_versions_accept() {
    assert_eq!(packed_files(), ["pptdif.exe", "README.md", "LICENSE.md"]);
}

#[test]
fn upgrade_replaces_the_running_executable_after_verifying_it() {
    let fixture = Fixture::new();
    let installed = fixture.installed();
    let new = new_executable();
    fixture.publish(&new);

    let check = envelope(&fixture.run(Some(OLDER), &["upgrade", "--check"]), true);
    assert_eq!(check["result"]["status"], "update_available");
    assert_eq!(check["result"]["currentVersion"], OLDER);
    assert_eq!(check["result"]["latestVersion"], CURRENT);
    assert_eq!(fixture.origin.heads().len(), 1, "--check downloads no archive");
    assert_eq!(fixture.installed(), installed);

    let upgraded = envelope(&fixture.run(Some(OLDER), &["upgrade"]), true);
    assert_eq!(upgraded["result"]["status"], "upgraded");
    assert_eq!(upgraded["result"]["releaseUrl"], format!("https://github.com/cpaikr/pptdif/releases/tag/v{CURRENT}"));
    assert_eq!(fixture.installed(), new);

    // The new executable runs, and removes what the upgrade left: on Windows
    // the replaced one, which still ran then, and what v0.0.18 and before did.
    std::fs::write(fixture.directory.path().join(".pptdif-new-1.exe"), "left").unwrap();
    let current = envelope(&fixture.run(Some(CURRENT), &["upgrade"]), true);
    assert_eq!(current["result"]["status"], "up_to_date");
    assert_eq!(fixture.leftovers(), [""; 0]);
}

#[test]
fn a_source_build_never_replaces_itself_or_asks_github() {
    let fixture = Fixture::new();
    fixture.publish(&new_executable());
    for args in [&["upgrade"][..], &["upgrade", "--check"]] {
        let output = envelope(&fixture.run(None, args), false);
        assert_eq!(output["error"]["code"], "unmanaged_installation");
        let hint = output["error"]["hint"].as_str().unwrap();
        assert!(hint.contains("cargo install") && hint.contains("pptdif-cli"), "{hint}");
    }
    assert_eq!(fixture.origin.heads(), [""; 0]);
    for (version, installation) in [(None, "source"), (Some(OLDER), "release_archive")] {
        let version: Value = serde_json::from_slice(&fixture.run(version, &["version"]).stdout).unwrap();
        assert_eq!(version["result"]["installation"], installation);
    }
}
