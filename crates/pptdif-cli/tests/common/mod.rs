//! A local server in the place of github.com, for the tests of release checks
//! and upgrades. Debug builds ask it when `PPTDIF_RELEASE_ORIGIN` names it.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::json;

/// The one target the release workflow builds an archive for.
pub const TARGET: &str = "x86_64-pc-windows-msvc";
/// Nothing listens here. The local server is asked directly, whatever proxy
/// the computer uses.
pub const DEAD_PROXY: (&str, &str) = ("ALL_PROXY", "http://127.0.0.1:9");

const LATEST_MANIFEST: &str = "/cpaikr/pptdif/releases/latest/download/release-manifest.json";

/// The server: what it has by path (404 for any other), and the head of every
/// request it got.
pub struct Origin {
    pub address: String,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    heads: Arc<Mutex<Vec<String>>>,
}

impl Origin {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let origin = Self { address, files: Arc::default(), heads: Arc::default() };
        let (files, heads) = (origin.files.clone(), origin.heads.clone());
        thread::spawn(move || {
            for socket in listener.incoming().flatten() {
                let (files, heads) = (files.clone(), heads.clone());
                thread::spawn(move || serve(&socket, &files, &heads));
            }
        });
        origin
    }

    /// Publishes `version` as the latest release, with an archive whose digest
    /// is `sha256`, as the release workflow does.
    pub fn publish(&self, version: &str, sha256: &str) {
        let tag = format!("v{version}");
        let archive = format!("pptdif-{tag}-{TARGET}.zip");
        let targets = json!([{"target": TARGET, "archive": archive, "sha256": sha256}]);
        let manifest = json!({"version": version, "tag": tag, "sourceRevision": "0", "targets": targets});
        self.put(LATEST_MANIFEST, manifest.to_string().into_bytes());
    }

    pub fn put(&self, path: &str, file: Vec<u8>) {
        self.files.lock().unwrap().insert(path.to_owned(), file);
    }

    /// The head of every request so far.
    pub fn heads(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }
}

fn serve(mut socket: &TcpStream, files: &Mutex<HashMap<String, Vec<u8>>>, heads: &Mutex<Vec<String>>) {
    let mut head = String::new();
    let mut reader = BufReader::new(socket);
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head).is_ok_and(|read| read > 0) {
            continue;
        }
        return;
    }
    let path = head.split_whitespace().nth(1).unwrap_or_default().to_owned();
    heads.lock().unwrap().push(head);
    let (status, body) = files.lock().unwrap().get(&path).map_or((404, Vec::new()), |file| (200, file.clone()));
    let start = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = socket.write_all(start.as_bytes()).and_then(|()| socket.write_all(&body));
}
