# Ratres

A small app for Linux that keeps track of your things, hardware first: what you have and where it is. Built with Rust and GTK 4.

The name is "sertar" (Romanian for *drawer*) written backwards.

Ratres is built by Claude, the AI made by Anthropic, and tested by ThinkRoot. It is a [ThinkOpen](https://thinkopen.ro) project.

> **Status:** Ratres grew out of RootStock (and, before it, ProductApp in Java). Version 0.2.0 was the first public one; 0.3.0 added import and export, printing and QR code labels; 0.4.0 changes several items at once, prints labels by category too and makes search more precise.

## What it does

- **Every item** with its name, category and subcategories, location, quantity, state, tags, notes and a picture.
- **Search** as you type, with or without diacritics, from the start of words and with whole numbers; the whole name of a location ("box 2") shows only what is in it.
- **Several items at once**: select them with Ctrl+click, Shift+click or Ctrl+A, then change their category, location, state or tags in one go, or delete them.
- **Import and export**: the whole list with pictures (ZIP), a table for LibreOffice or Excel (CSV), the data for other programs (JSON). Import also takes a table made by hand or a list from RootStock.
- **Print** what the list shows, grouped by location, or **QR code labels** by location or by category: a title, a small line and a code that holds what is inside, as plain text read without the internet.
- **Order with less work**: typos in location names, suggested categories, renaming and merging categories, subcategories and locations. Every big change can be undone.
- **Keyboard first**: every command has a key; the shortcuts window (<kbd>Ctrl</kbd>+<kbd>?</kbd>) lists them all.
- Romanian and English, following your system language.

The full guide, with the format of every import file, is in the [documentation](https://ratres.thinkopen.ro/docs.html).

## Installing

Ratres comes as a Flatpak, from the signed [ThinkOpen Flatpak repository](https://flatpak.thinkopen.ro/), and as an AppImage, on the [releases page](https://github.com/ThinkRoot99/Ratres/releases). Both run on Debian 13, Ubuntu 24.04 and Linux Mint 22 or newer, Fedora, openSUSE Leap 16, Arch and other distributions at least as recent. For macOS 15 or newer there are `.dmg` files on the same releases page.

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

**From the releases page**, the `io.github.ThinkRoot99.Ratres.flatpakref` file does the same: open it in GNOME Software or Discover, or run `flatpak install --user io.github.ThinkRoot99.Ratres.flatpakref`. It installs from the ThinkOpen repository, so updates arrive by themselves.

### AppImage

The AppImage carries everything it needs; nothing else has to be installed.

1. Download `Ratres-<version>-x86_64.AppImage` from the [releases page](https://github.com/ThinkRoot99/Ratres/releases) and put it where you want to keep it, for example in `~/Applications`.
2. Make it executable: right-click it, Properties, Permissions, allow running it as a program; or in a terminal:
   ```
   chmod +x Ratres-<version>-x86_64.AppImage
   ```
3. Double-click it, or run `./Ratres-<version>-x86_64.AppImage`.

At every start, Ratres adds itself to the applications menu. If you move the file, the menu entry follows it at the next start. For a new version, download it, start it once and delete the old file; Gear Lever and AppImageUpdate can also update it.

### macOS

The [releases page](https://github.com/ThinkRoot99/Ratres/releases) has `Ratres-<version>-macos-arm64.dmg` for Macs with Apple Silicon and `Ratres-<version>-macos-x86_64.dmg` for Intel Macs, both for macOS 15 or newer. The macOS version is new and has only been tried on virtual Macs.

1. Open the `.dmg` and drag Ratres onto Applications.
2. Ratres is not signed by Apple, so macOS stops it the first time: go to System Settings, Privacy & Security, and press Open Anyway; or run `xattr -dr com.apple.quarantine /Applications/Ratres.app`.

Shortcuts use ⌘ instead of Ctrl. The `.dmg` files are built on GitHub Actions (`.github/workflows/macos.yml`, `macos/construieste.sh`): GTK and libadwaita from Homebrew, gathered inside `Ratres.app`.

### Uninstalling

Uninstalling removes the app, not your list: it stays in `~/.ratres`.

**AppImage:** delete the `.AppImage` file, then its menu entry and icons:

```
rm ~/.local/share/applications/io.github.ThinkRoot99.Ratres.desktop
rm ~/.local/share/icons/hicolor/scalable/apps/io.github.ThinkRoot99.Ratres.svg
rm ~/.local/share/icons/hicolor/symbolic/apps/io.github.ThinkRoot99.Ratres-symbolic.svg
```

**macOS:** move Ratres from Applications to the Bin.

**Flatpak:**

```
flatpak uninstall io.github.ThinkRoot99.Ratres
flatpak uninstall --unused
```

## Where your data lives

Everything is in `~/.ratres`:

- `products.json`: every item, saved after each change, written safely (a new file replaces the old one only when it is complete) with a backup, `products.json.bak`;
- `locations.json`: the descriptions you wrote for your locations, if any;
- `images/`: the pictures of your items, copied here so the folder stays complete when you move it.

To back up your list or move it to another computer, copy the whole folder, or use **Export the whole list, with pictures (ZIP)** from the menu.

## Building from source

You need Rust (1.88 or newer), GTK 4.18 and libadwaita 1.8 or newer, with their development files.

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
