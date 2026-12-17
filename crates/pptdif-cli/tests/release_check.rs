//! The update check as an external process, against a local release origin.
//!
//! `PPTDIF_RELEASE_ORIGIN` replaces github.com in debug builds, which is what
//! `cargo test` runs; release builds ignore it, so these tests run only in
//! debug builds.
#![cfg(debug_assertions)]

use std::{
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    process::{Command, Output},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const LATEST_MANIFEST_PATH: &str = "/cpaikr/pptdif/releases/latest/download/release-manifest.json";
const ASSET_PATH: &str = "/release-assets/release-manifest.json";

#[derive(Clone)]
enum Releases {
    Manifest(String),
    Status(u16),
    Delay(Duration),
}

/// A local release origin, a scratch directory with two decks, and a cache.
struct Fixture {
    origin: String,
    directory: PathBuf,
    releases: Arc<Mutex<Releases>>,
    release_requests: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    server: Option<thread::JoinHandle<()>>,
}

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let directory = std::env::temp_dir().join(format!(
            "pptdif-release-check-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir(&directory).unwrap();
        std::fs::write(directory.join("a.pptx"), pptdif_fixtures::basic().to_bytes()).unwrap();
        std::fs::write(directory.join("b.pptx"), pptdif_fixtures::basic().to_bytes()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let releases = Arc::new(Mutex::new(Releases::Status(500)));
        let release_requests = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let server = {
            let (releases, release_requests, stop) = (releases.clone(), release_requests.clone(), stop.clone());
            thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((socket, _)) => {
                            let (releases, release_requests) = (releases.clone(), release_requests.clone());
                            thread::spawn(move || serve(socket, &releases, &release_requests));
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(error) => panic!("fixture accept: {error}"),
                    }
                }
            })
        };
        Self { origin, directory, releases, release_requests, stop, server: Some(server) }
    }

    fn set_releases(&self, releases: Releases) {
        *self.releases.lock().unwrap() = releases;
    }

    fn cache_directory(&self) -> PathBuf {
        self.directory.join("cache")
    }

    fn cache_file(&self) -> PathBuf {
        self.cache_directory().join("release-check-v1.json")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_pptdif"));
        command
            .args(args)
            .current_dir(&self.directory)
            .env("PPTDIF_RELEASE_ORIGIN", &self.origin)
            .env("PPTDIF_CACHE_DIR", self.cache_directory())
            .env_remove("PPTDIF_NO_UPDATE_CHECK");
        command
    }

    fn compare(&self) -> Command {
        self.command(&["compare", "a.pptx", "b.pptx"])
    }

    fn requests(&self) -> usize {
        self.release_requests.load(Ordering::SeqCst)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.server.take().unwrap().join().unwrap();
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// The manifest the release workflow publishes for `version`; `target`
/// names its one archive.
fn manifest(version: &str, target: &str) -> String {
    json!({
        "version": version, "tag": format!("v{version}"), "sourceRevision": "0",
        "targets": [{"target": target, "archive": format!("pptdif-v{version}-{target}.zip"), "sha256": "0"}],
    })
    .to_string()
}

fn serve(mut socket: std::net::TcpStream, releases: &Mutex<Releases>, release_requests: &AtomicUsize) {
    // Windows inherits the listener's nonblocking mode on accepted sockets.
    socket.set_nonblocking(false).unwrap();
    socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut request = Vec::new();
    let mut byte = [0];
    while !request.ends_with(b"\r\n\r\n") {
        if socket.read_exact(&mut byte).is_err() {
            return;
        }
        request.push(byte[0]);
    }
    let headers = String::from_utf8(request).unwrap();
    let path = headers.split_whitespace().nth(1).unwrap_or_default();
    // Like github.com, the latest-release link redirects to the asset host.
    let (status, body, location) = if path == LATEST_MANIFEST_PATH {
        release_requests.fetch_add(1, Ordering::SeqCst);
        let releases = releases.lock().unwrap().clone();
        match releases {
            Releases::Manifest(_) => (302, Vec::new(), Some(ASSET_PATH)),
            Releases::Status(status) => (status, b"Not Found".to_vec(), None),
            Releases::Delay(delay) => {
                thread::sleep(delay);
                (302, Vec::new(), Some(ASSET_PATH))
            }
        }
    } else if path == ASSET_PATH {
        match releases.lock().unwrap().clone() {
            Releases::Manifest(body) => (200, body.into_bytes(), None),
            _ => (404, Vec::new(), None),
        }
    } else {
        (404, Vec::new(), None)
    };
    let location = location.map_or_else(String::new, |path| format!("Location: {path}\r\n"));
    let headers = format!(
        "HTTP/1.1 {status} Fixture\r\nContent-Type: application/octet-stream\r\n{location}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = socket.write_all(headers.as_bytes());
    let _ = socket.write_all(&body);
}

/// This build's archive target, or `None` where pptdif builds from source.
fn target() -> Option<String> {
    let output = Command::new(env!("CARGO_BIN_EXE_pptdif")).arg("version").output().unwrap();
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    value["result"]["target"].as_str().map(str::to_owned)
}

fn this_target() -> String {
    target().unwrap_or_else(|| "x86_64-pc-windows-msvc".to_owned())
}

fn newer_version() -> String {
    let major: u64 = CURRENT.split('.').next().unwrap().parse().unwrap();
    format!("{}.0.0", major + 1)
}

fn success(output: &Output) -> Value {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let text = std::str::from_utf8(&output.stdout).unwrap();
    assert!(text.ends_with('\n') && text.lines().count() == 1, "one line: {text:?}");
    serde_json::from_slice(&output.stdout).expect("one JSON envelope")
}

#[test]
fn update_notice_is_advisory_and_leaves_the_primary_result_unchanged() {
    let fixture = Fixture::new();
    let latest = newer_version();
    fixture.set_releases(Releases::Manifest(manifest(&latest, &this_target())));

    let mut checked = success(&fixture.compare().output().unwrap());
    let advisories = checked.as_object_mut().unwrap().remove("advisories").expect("update advisory");
    assert_eq!(advisories.as_array().unwrap().len(), 1);
    let advisory = &advisories[0];
    assert_eq!(advisory["code"], "update_available");
    assert_eq!(advisory["check"]["latestVersion"], latest.as_str());
    assert_eq!(advisory["check"]["distribution"], "complete");
    assert_eq!(advisory["check"]["freshness"], "fresh");
    assert!(advisory["message"].as_str().unwrap().contains(&format!("--tag v{latest}")));
    assert_eq!(fixture.requests(), 1);

    let unchecked = success(&fixture.compare().env("PPTDIF_NO_UPDATE_CHECK", "1").output().unwrap());
    assert_eq!(checked, unchecked, "only advisories differ");

    // Cached evidence answers later invocations without another request.
    let cached = success(&fixture.compare().output().unwrap());
    assert_eq!(cached["advisories"][0]["code"], "update_available");
    assert_eq!(fixture.requests(), 1);

    // A comparison written to a file carries it on its summary envelope.
    let written = success(
        &fixture
            .command(&["compare", "a.pptx", "b.pptx", "--format", "html", "-o", "r.html", "--no-images"])
            .output()
            .unwrap(),
    );
    assert_eq!(written["advisories"][0]["code"], "update_available");
}

#[test]
fn a_release_without_this_targets_archive_is_incomplete_unless_built_from_source() {
    let fixture = Fixture::new();
    fixture.set_releases(Releases::Manifest(manifest(&newer_version(), "other-target")));
    let value = success(&fixture.compare().output().unwrap());
    let advisory = &value["advisories"][0];
    if target().is_some() {
        assert_eq!(advisory["code"], "update_incomplete_distribution");
        assert_eq!(advisory["check"]["distribution"], "incomplete_distribution");
    } else {
        assert_eq!(advisory["code"], "update_available");
        assert!(advisory["message"].as_str().unwrap().contains("cargo install"));
    }
}

#[test]
fn equal_release_is_quiet_and_the_explicit_report_is_complete() {
    let fixture = Fixture::new();
    fixture.set_releases(Releases::Manifest(manifest(CURRENT, &this_target())));
    let value = success(&fixture.compare().output().unwrap());
    assert!(value.get("advisories").is_none(), "{value}");

    let report = success(&fixture.command(&["version", "--check"]).output().unwrap());
    assert_eq!(report["command"], "version");
    assert_eq!(report["result"]["version"], CURRENT);
    let check = &report["result"]["releaseCheck"];
    assert_eq!(check["comparison"], "equal");
    assert_eq!(check["freshness"], "fresh");
    assert_eq!(check["latestVersion"], CURRENT);
    assert!((0..5).contains(&check["ageSeconds"].as_u64().unwrap()));
    assert!(check["releaseUrl"].as_str().unwrap().ends_with(&format!("/tag/v{CURRENT}")));
    assert!(report.get("advisories").is_none());
}

#[test]
fn missing_latest_manifest_means_no_stable_release() {
    let fixture = Fixture::new();
    fixture.set_releases(Releases::Status(404));
    let value = success(&fixture.compare().output().unwrap());
    assert!(value.get("advisories").is_none(), "{value}");
    let report = success(&fixture.command(&["version", "--check"]).output().unwrap());
    let check = &report["result"]["releaseCheck"];
    assert_eq!(check["comparison"], "no_stable_release");
    assert_eq!(check["freshness"], "fresh");
    assert_eq!(fixture.requests(), 1, "cached absence is not refetched");
}

#[test]
fn failed_refresh_keeps_stale_evidence_and_waits_for_the_cooldown() {
    let fixture = Fixture::new();
    std::fs::create_dir_all(fixture.cache_directory()).unwrap();
    let stale = json!({
        "target": target(),
        "origin": fixture.origin.trim_end_matches('/'),
        "evidence": {"observedAt": "2020-01-01T00:00:00Z", "latest": {
            "version": CURRENT, "url": "https://example.test/current", "distribution": "complete"}},
        "lastFailureAt": null,
    });
    std::fs::write(fixture.cache_file(), stale.to_string()).unwrap();
    fixture.set_releases(Releases::Status(503));

    let value = success(&fixture.compare().output().unwrap());
    let advisory = &value["advisories"][0];
    assert_eq!(advisory["code"], "update_check_stale");
    assert_eq!(advisory["check"]["freshness"], "stale");
    assert_eq!(advisory["check"]["observedAt"], "2020-01-01T00:00:00Z");
    assert!(advisory["check"]["lastRefreshFailedAt"].is_string());
    assert!(advisory["check"]["problems"][0].as_str().unwrap().contains("503"));
    assert_eq!(fixture.requests(), 1);

    let again = success(&fixture.compare().output().unwrap());
    assert_eq!(again["advisories"][0]["code"], "update_check_stale");
    assert_eq!(fixture.requests(), 1, "retry waits for the cooldown");
}

#[test]
fn corrupt_cache_is_replaced_and_reported_without_failing() {
    let fixture = Fixture::new();
    std::fs::create_dir_all(fixture.cache_directory()).unwrap();
    std::fs::write(fixture.cache_file(), b"{not json").unwrap();
    fixture.set_releases(Releases::Manifest(manifest(CURRENT, &this_target())));
    let value = success(&fixture.compare().output().unwrap());
    assert_eq!(value["advisories"][0]["code"], "update_check_problem");
    let value = success(&fixture.compare().output().unwrap());
    assert!(value.get("advisories").is_none(), "{value}");
}

#[test]
fn refresh_budget_exhaustion_stays_advisory() {
    let fixture = Fixture::new();
    fixture.set_releases(Releases::Delay(Duration::from_secs(8)));
    let started = Instant::now();
    let value = success(&fixture.compare().output().unwrap());
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    assert_eq!(value["ok"], true);
    let advisory = &value["advisories"][0];
    assert_eq!(advisory["code"], "update_check_unavailable");
    assert!(advisory["check"]["problems"][0].as_str().unwrap().contains("budget"));
}

#[test]
fn only_a_successful_json_comparison_checks() {
    let fixture = Fixture::new();
    fixture.set_releases(Releases::Manifest(manifest(&newer_version(), &this_target())));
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
    assert_eq!(fixture.requests(), 0);
    assert!(!fixture.cache_directory().exists());
}

#[test]
fn opt_out_disables_incidental_and_explicit_checks() {
    let fixture = Fixture::new();
    fixture.set_releases(Releases::Manifest(manifest(&newer_version(), &this_target())));
    let value = success(&fixture.compare().env("PPTDIF_NO_UPDATE_CHECK", "1").output().unwrap());
    assert!(value.get("advisories").is_none());
    let report =
        success(&fixture.command(&["version", "--check"]).env("PPTDIF_NO_UPDATE_CHECK", "1").output().unwrap());
    let check = &report["result"]["releaseCheck"];
    assert_eq!(check["freshness"], "unavailable");
    assert!(check["problems"][0].as_str().unwrap().contains("PPTDIF_NO_UPDATE_CHECK"));
    assert_eq!(fixture.requests(), 0);
    assert!(!fixture.cache_directory().exists());

    // "0" keeps checks on.
    let value = success(&fixture.compare().env("PPTDIF_NO_UPDATE_CHECK", "0").output().unwrap());
    assert_eq!(value["advisories"][0]["code"], "update_available");
}

#[test]
fn a_relative_cache_override_is_reported_and_nothing_is_fetched() {
    let fixture = Fixture::new();
    fixture.set_releases(Releases::Manifest(manifest(&newer_version(), &this_target())));
    let value = success(&fixture.compare().env("PPTDIF_CACHE_DIR", "relative").output().unwrap());
    let advisory = &value["advisories"][0];
    assert_eq!(advisory["code"], "update_check_unavailable");
    assert!(advisory["message"].as_str().unwrap().contains("PPTDIF_CACHE_DIR must be an absolute"));
    assert_eq!(fixture.requests(), 0, "no cache, no incidental request");
}

#[test]
fn a_report_written_over_the_cache_file_is_left_alone() {
    let fixture = Fixture::new();
    std::fs::create_dir_all(fixture.cache_directory()).unwrap();
    let report = fixture.cache_file();
    let run = fixture
        .command(&["compare", "a.pptx", "b.pptx", "--format", "html", "--no-images", "-o"])
        .arg(&report)
        .output()
        .unwrap();
    let value = success(&run);
    assert!(value.get("advisories").is_none(), "{value}");
    assert_eq!(fixture.requests(), 0);
    assert!(std::fs::read_to_string(&report).unwrap().starts_with("<!doctype html>"));
}

#[cfg(unix)]
#[test]
fn a_named_pipe_in_place_of_the_cache_does_not_block() {
    let fixture = Fixture::new();
    std::fs::create_dir_all(fixture.cache_directory()).unwrap();
    assert!(Command::new("mkfifo").arg(fixture.cache_file()).status().unwrap().success());
    let mut child = fixture.compare().stdout(std::process::Stdio::piped()).spawn().unwrap();
    let started = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > std::time::Duration::from_secs(20) {
            child.kill().unwrap();
            panic!("the comparison blocked on the cache");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let value = success(&child.wait_with_output().unwrap());
    assert!(value["advisories"][0]["check"]["problems"][0].as_str().unwrap().contains("not a regular file"), "{value}");
}
