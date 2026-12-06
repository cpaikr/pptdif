# Installing pptdif

`pptdif` is a single executable with no runtime dependencies; it does not
need PowerPoint (only `--images` in the HTML report does).

## From a release

Releases carry one archive, for Windows x64. When the repository has
published releases, download it from the Releases page, extract
`pptdif.exe`, and put it on `PATH`. Check with `pptdif --version`. On other
platforms, build from source.

## From source

With a Rust toolchain (1.88 or later):

```bash
cargo install --locked --git https://github.com/cpaikr/pptdif pptdif-cli
```

or, in a checkout:

```bash
cargo build --release
```

and use `target/release/pptdif` (`pptdif.exe` on Windows).

## Updating

A JSON `compare` checks GitHub for the latest release when its cached
answer is a day old (after a failed request, an hour) and, when one is newer, adds an `update_available` advisory to its
envelope naming the version and the release page. `pptdif version --check`
reports the check on request. To update, repeat how pptdif was installed: download the
newer archive and replace `pptdif.exe`, or rerun the `cargo install`
command above with `--tag v<version>` (for example `--tag v0.0.2`).
pptdif never updates itself.

The check needs `github.com`; it adds at most 1.5 seconds to a comparison
and caches what it learned under `%LOCALAPPDATA%\pptdif\cache` (Windows),
`~/Library/Caches/pptdif` (macOS), or `$XDG_CACHE_HOME/pptdif` or
`~/.cache/pptdif` (elsewhere); `PPTDIF_CACHE_DIR` moves it.
`PPTDIF_NO_UPDATE_CHECK=1` turns checks off.

## After installing

Run `pptdif --version`, then resume the task. A comparison failure with an
`error.code` (for example `unsupported_format` for a legacy `.ppt` file) is
not an installation problem; read its `hint`.
