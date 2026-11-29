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
