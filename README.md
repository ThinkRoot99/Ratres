# Ratres

A small app for Linux that keeps track of your things, hardware first: what you have and where it is. Built with Rust and GTK 4.

The name is "sertar" (Romanian for *drawer*) written backwards.

Ratres is built by Claude, the AI made by Anthropic, and tested by ThinkRoot. It is a [ThinkOpen](https://thinkopen.ro) project.

> **Status:** Ratres grew out of RootStock (and, before it, ProductApp in Java). Version 0.2.0 is the first public one; import, export, printing and labels for your boxes come next.

## Installing

Ratres comes as a Flatpak, from the signed [ThinkOpen Flatpak repository](https://flatpak.thinkopen.ro/), and as an AppImage, on the [releases page](https://github.com/ThinkRoot99/Ratres/releases). Both run on Debian 13, Ubuntu 24.04 and Linux Mint 22 or newer, Fedora, openSUSE Leap 16, Arch and other distributions at least as recent.

### Flatpak (recommended)

Flatpak must be installed and Flathub added (the GNOME 51 runtime Ratres runs on comes from there). Most distributions have both; on Debian, run `sudo apt install flatpak` and follow [flathub.org/setup](https://flathub.org/setup).

**For you only**, without a password:

```
flatpak install --user https://flatpak.thinkopen.ro/io.github.ThinkRoot99.Ratres.flatpakref
```

**For all users** of the computer, with your administrator password:

```
flatpak install https://flatpak.thinkopen.ro/io.github.ThinkRoot99.Ratres.flatpakref
```

The ThinkOpen repository is added by itself, as `thinkopen`, if you do not have it already from Lanruj. Where GNOME Software or Discover is installed, opening the [install file](https://flatpak.thinkopen.ro/io.github.ThinkRoot99.Ratres.flatpakref) and pressing Install does the same. **Updates** arrive by themselves, with your other apps.

**Without the repository**, the `ratres.flatpak` file from the releases page installs with `flatpak install --user ratres.flatpak`; it links itself to the repository, so it gets updates too.

### AppImage

The AppImage carries everything it needs; nothing else has to be installed.

1. Download `Ratres-<version>-x86_64.AppImage` from the [releases page](https://github.com/ThinkRoot99/Ratres/releases) and put it where you want to keep it, for example in `~/Applications`.
2. Make it executable: right-click it, Properties, Permissions, allow running it as a program; or in a terminal:
   ```
   chmod +x Ratres-<version>-x86_64.AppImage
   ```
3. Double-click it, or run `./Ratres-<version>-x86_64.AppImage`.

At every start, Ratres adds itself to the applications menu. If you move the file, the menu entry follows it at the next start. For a new version, download it, start it once and delete the old file; Gear Lever and AppImageUpdate can also update it.

### Uninstalling

Uninstalling removes the app, not your list: it stays in `~/.ratres`.

**AppImage:** delete the `.AppImage` file, then its menu entry and icons:

```
rm ~/.local/share/applications/io.github.ThinkRoot99.Ratres.desktop
rm ~/.local/share/icons/hicolor/scalable/apps/io.github.ThinkRoot99.Ratres.svg
rm ~/.local/share/icons/hicolor/symbolic/apps/io.github.ThinkRoot99.Ratres-symbolic.svg
```

**Flatpak:**

```
flatpak uninstall io.github.ThinkRoot99.Ratres
flatpak uninstall --unused
```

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

## Building the packages

The Flatpak, from the `flatpak` folder:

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
