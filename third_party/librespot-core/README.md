# librespot-core, carried in this repository

This is `core/` of https://github.com/crmne/librespot at
`46053103d75932e3fa66250d794d4dd827e67c93`, the revision the other librespot
crates come from, with a small privacy patch. `Cargo.toml` names it in
`[patch.crates-io]` and in `[patch."https://github.com/crmne/librespot"]`,
so the other librespot crates use this copy too.

The manifest differs from upstream's only as a copy outside the librespot
workspace must: the workspace's values are written out, `librespot-oauth` and
`librespot-protocol` are named by version (and come from the fork through the
patch above), and the workspace's lint table is left out. `core/tests` is left
out, as it signs in to Spotify. `LICENSE` is librespot's.

When the fork's revision changes, copy `core/` again and carry the patch over.
The directory is not called `vendor`, because `cargo vendor` (the RPM build)
deletes what it finds in that one.

## The patch

What a copy says about itself and its computer is the same for every copy:

- `src/spclient.rs`, the client token request: Windows, macOS and Linux send
  the fixed values in `src/version.rs` in place of the computer's exact build,
  kernel release and distribution version. Android and iOS are as they were:
  Spotify refuses a client token for a mobile version it does not know.
- `src/connection/mod.rs`, the login packet, and the HTTP user agent in
  `src/http_client.rs` (through `VERSION_STRING`): "PC desktop", and Spotify's
  desktop version, in place of librespot's name, version and revision.
- `build.rs` and the build dependencies it needed are gone, and with them the
  eight random characters it made for each build and the revision and build
  dates in `src/version.rs`. `src/version.rs` holds the fixed values instead.
