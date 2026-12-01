# Ratres

A small app for Linux that keeps track of your things, hardware first: what you have and where it is. Built with Rust and GTK 4.

The name is "sertar" (Romanian for *drawer*) written backwards.

Ratres is built by Claude, the AI made by Anthropic, and tested by ThinkRoot. It is a [ThinkOpen](https://thinkopen.ro) project.

> **Status:** early development. Ratres grew out of RootStock (and, before it, ProductApp in Java). Version 0.1 is the move to its new name, identity and data folder; the new interface comes next.

## Where your data lives

Everything is in `~/.ratres`:

- `products.json`: every item, saved after each change, written safely (a new file replaces the old one only when it is complete) with a backup, `products.json.bak`;
- `images/`: the pictures of your items, copied here so the folder stays complete when you move it.

## Building from source

You need Rust (1.88 or newer) and GTK 4.14 or newer, with its development files.

```
cargo build --release
./target/release/ratres
```

A build from source is a **development build** and never touches your real data: it uses its own application id (`io.github.ThinkRoot99.Ratres.Devel`), shows "Ratres (dezvoltare)" in its title and keeps its data in `~/.local/share/ratres-dezvoltare` (or in the folder given with `RATRES_DIR`):

```
RATRES_DIR=/path/to/a/test/folder ./target/release/ratres
```

The packages are built with `RATRES_PACHET=1`, which makes them the final version that uses `~/.ratres`.

## Flatpak

From the `flatpak` folder:

```
flatpak-builder --user --install --force-clean build-dir io.github.ThinkRoot99.Ratres.yml
```

After a change in `Cargo.lock`, refresh the offline sources with `python3 flatpak/genereaza-surse.py > flatpak/cargo-sources.json`.

## Tests

```
cargo test
```

## Licence

Ratres is free software, released under the GNU General Public License, version 3 or later (GPL-3.0-or-later). See [LICENSE](LICENSE).
