//! Which commands look for a newer release, where, and what they say, as an
//! external process against a local release origin. How a check behaves (its
//! cache, its budget, what goes wrong) is `dif-cli`'s and tested there.
//!
//! Debug builds take the origin from `PPTDIF_RELEASE_ORIGIN`; without it they
//! never check unasked, which keeps every other test offline. Release builds
//! ignore it, so these tests run only with debug assertions.
#![cfg(debug_assertions)]

mod common;

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::{Value, json};

use common::{DEAD_PROXY, Origin, TARGET};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const NEWER: &str = "999.0.0";

/// A release origin with a newer release, two decks, and a cache.
struct Fixture {
    origin: Origin,
    directory: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        for name in ["a.pptx", "b.pptx"] {
            std::fs::write(directory.path().join(name), pptdif_fixtures::basic().to_bytes()).unwrap();
        }
        let origin = Origin::start();
        origin.publish(NEWER, "0");
        Self { origin, directory }
    }

    fn cache_file(&self) -> PathBuf {
        self.directory.path().join("cache").join("release-check-v2.json")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_pptdif"));
        command
            .args(args)
            .current_dir(self.directory.path())
            .env("PPTDIF_RELEASE_ORIGIN", &self.origin.address)
            .env("PPTDIF_CACHE_DIR", self.directory.path().join("cache"))
            .env(DEAD_PROXY.0, DEAD_PROXY.1)
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .env_remove("PPTDIF_NO_UPDATE_CHECK")
            .env_remove("PPTDIF_FIXTURE_ARCHIVE_TARGET");
        command
    }

    fn compare(&self) -> Command {
        self.command(&["compare", "a.pptx", "b.pptx"])
    }
}

fn success(command: &mut Command) -> Value {
    let Output { status, stdout, stderr } = command.output().unwrap();
    assert!(status.success() && stderr.is_empty(), "{}", String::from_utf8_lossy(&stdout));
    serde_json::from_slice(&stdout).expect("one JSON envelope")
}

#[test]
fn a_comparison_says_that_a_newer_release_is_out() {
    let fixture = Fixture::new();
    let mut envelope = success(&mut fixture.compare());
    let advisories = envelope.as_object_mut().unwrap().remove("advisories").expect("an advisory");
    assert_eq!(advisories.as_array().unwrap().len(), 1);
    assert_eq!(advisories[0]["code"], "update_available");
    assert_eq!(advisories[0]["check"]["latestVersion"], NEWER);
    let message = advisories[0]["message"].as_str().unwrap();
    assert!(message.contains(&format!("pptdif {NEWER} is available")), "{message}");
    assert!(message.contains("cpaikr/pptdif") && message.contains(&format!("--tag v{NEWER} pptdif-cli")), "{message}");
    let quiet = success(fixture.compare().env("PPTDIF_NO_UPDATE_CHECK", "1"));
    assert_eq!(envelope, quiet, "only the advisory differs");

    // A release archive's executable is told to upgrade itself, and a
    // comparison that went to a file says so on its summary.
    let to_file = ["compare", "a.pptx", "b.pptx", "--format", "html", "--no-images", "-o", "r.html"];
    let envelope = success(fixture.command(&to_file).env("PPTDIF_FIXTURE_ARCHIVE_TARGET", TARGET));
    let message = envelope["advisories"][0]["message"].as_str().unwrap();
    assert!(message.contains("`pptdif upgrade`") && !message.contains("cargo"), "{message}");

    let heads = fixture.origin.heads();
    assert_eq!(heads.len(), 1, "what the first comparison learned is kept");
    assert!(heads[0].to_lowercase().contains(&format!("user-agent: pptdif/{CURRENT}\r\n")), "{}", heads[0]);
}

#[test]
fn only_a_successful_json_comparison_checks() {
    let fixture = Fixture::new();
    for args in [
        &[][..],
        &["--help"],
        &["compare", "--help"],
        &["version", "--help"],
        &["--version"],
        &["version"],
        &["inspect", "a.pptx"],
        &["text", "a.pptx"],
        &["compare", "a.pptx", "b.pptx", "--format", "text"],
        &["compare", "a.pptx", "missing.pptx"],
        &["compare", "a.pptx"],
        &["missing-command"],
    ] {
        let output = fixture.command(args).output().unwrap();
        assert!(output.stderr.is_empty(), "{args:?}");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("\"advisories\""), "{args:?}");
    }
    assert_eq!(fixture.origin.heads(), [""; 0]);
    assert!(!fixture.cache_file().exists());
}

#[test]
fn version_reports_the_latest_release_when_asked() {
    let fixture = Fixture::new();
    let target = cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")).then_some(TARGET);
    let alone = json!({"version": CURRENT, "target": target, "installation": "source"});
    assert_eq!(success(&mut fixture.command(&["version"]))["result"], alone);

    let mut envelope = success(&mut fixture.command(&["version", "--check"]));
    assert!(envelope.get("advisories").is_none(), "the report is the result, not an advisory");
    let check = envelope["result"].as_object_mut().unwrap().remove("releaseCheck").unwrap();
    assert_eq!(envelope["result"], alone);
    assert_eq!((&check["comparison"], &check["freshness"]), (&json!("newer"), &json!("fresh")));
    assert_eq!(check["releaseUrl"], format!("https://github.com/cpaikr/pptdif/releases/tag/v{NEWER}"));
    assert_eq!(check["problems"], json!([]));

    let refused = success(fixture.command(&["version", "--check"]).env("PPTDIF_NO_UPDATE_CHECK", "1"));
    let problem = refused["result"]["releaseCheck"]["problems"][0].as_str().unwrap();
    assert!(problem.contains("PPTDIF_NO_UPDATE_CHECK"), "{problem}");
}

/// A cache folder set to where the user keeps files: none of a comparison's
/// own is taken for the cache and replaced.
#[test]
fn a_file_of_the_comparison_is_never_replaced_by_the_cache() {
    let fixture = Fixture::new();
    let cache = fixture.cache_file();
    std::fs::create_dir(cache.parent().unwrap()).unwrap();
    let deck = pptdif_fixtures::basic().to_bytes();
    let file = cache.to_str().unwrap();
    for args in [["compare", file, "a.pptx"], ["compare", "a.pptx", file]] {
        std::fs::write(&cache, &deck).unwrap();
        assert!(success(&mut fixture.command(&args)).get("advisories").is_none());
        assert_eq!(std::fs::read(&cache).unwrap(), deck);
    }
    let report = ["compare", "a.pptx", "b.pptx", "--format", "html", "--no-images", "--force", "-o", file];
    assert!(success(&mut fixture.command(&report)).get("advisories").is_none());
    assert!(std::fs::read_to_string(&cache).unwrap().starts_with("<!doctype html>"));
    assert_eq!(fixture.origin.heads(), [""; 0]);
}
