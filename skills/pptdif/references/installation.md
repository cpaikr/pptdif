# Installing pptdif

`pptdif` is a single executable with no runtime dependencies; it does not
need PowerPoint (only the HTML report's slide images do).

## From a release

Releases carry one archive, for Windows x64. When the repository has
published releases, download it from the Releases page, extract
`pptdif.exe`, and put it on `PATH`. Check with `pptdif --version`. On other
platforms, build from source.

## From source

With a Rust toolchain (1.89 or later):

```bash
cargo install --locked --git https://github.com/cpaikr/pptdif pptdif-cli
```

or, in a checkout:

```bash
cargo build --release
```

and use `target/release/pptdif` (`pptdif.exe` on Windows).

## Updating

A JSON `compare` asks GitHub for the latest release when its cached answer
is a day old (after a failed request, an hour) and, when a newer one is
known, adds an `update_available` advisory to its envelope naming the
version and how to update. `pptdif version --check` asks on request. In its
result, `installation` says how pptdif was installed,
`releaseCheck.comparison` is `newer` when there is a newer release, and
`releaseCheck.problems` says why a check failed.

- From a release archive (`installation: release_archive`): run
  `pptdif upgrade`. It downloads the newer archive, verifies its SHA-256
  and version, and replaces `pptdif.exe` in place; `pptdif upgrade --check`
  only reports what it would do. Releases before v0.0.2 have no `upgrade`
  command: download the archive and replace `pptdif.exe` once by hand.
- From source (`installation: source`): rerun the `cargo install` command
  above with `--tag v<version>` (for example `--tag v0.0.3`).
  `pptdif upgrade` refuses with `unmanaged_installation`.

pptdif never updates itself without `pptdif upgrade`. If an upgrade fails,
its `error.message` says whether the installation was left unchanged, and
`upgrade_recovery_required` names the one rename that restores it. If an
upgrade was killed and `pptdif.exe` is missing, rename the
`.pptdif-old-<pid>.exe` beside it back to `pptdif.exe`.

The check needs `github.com`; it adds at most 1.5 seconds to a comparison,
says nothing about the decks, and caches what it learned under `%LOCALAPPDATA%\pptdif\cache` (Windows),
`~/Library/Caches/pptdif` (macOS), or `$XDG_CACHE_HOME/pptdif` or
`~/.cache/pptdif` (elsewhere); `PPTDIF_CACHE_DIR` moves it.
`PPTDIF_NO_UPDATE_CHECK=1` turns checks off; it does not affect
`pptdif upgrade`, which asks GitHub only when run.

## After installing

Run `pptdif --version`, then resume the task. A comparison failure with an
`error.code` (for example `unsupported_format` for a legacy `.ppt` file) is
not an installation problem; read its `hint`.
