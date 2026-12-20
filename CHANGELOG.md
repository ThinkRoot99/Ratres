# Changelog

All notable changes to Ratres are listed here, newest first.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Ratres is stable: new versions come as new features are ready, and there is no set date for a 1.0.

## [Unreleased]

## [0.5.1] - 2026-12-20

### Fixed
- **A save that fails is now shown.** If the list or the location descriptions cannot be saved (a full disk, a folder without write permission), a message at the bottom of the window says so, instead of the changes being lost without a word.
- **Importing a list (`products.json`) only takes pictures from its own folder.** A picture path in the list that pointed elsewhere on the disk (`../…` or a full path) could make Ratres copy that file into its pictures folder; such paths are now skipped.
- **A ZIP export that would be too big now stops with a message** instead of writing a broken archive (over 4 GB or over 65,535 files).
- **Importing an archive no longer goes through a shared temporary folder**: the pictures are unpacked next to Ratres's own pictures folder.
- **Saving the list writes it fully to the disk before replacing the old file**, so a power cut right after saving cannot leave an empty list behind.

### Changed
- Tidier code: unneeded copies of data are gone and a few functions are simpler. Nothing changes in how Ratres looks or works.
- Rust 1.97 is now the stated minimum for building Ratres, the version the AppImage is built with.

## [0.5.0] - 2026-12-11

### Added
- **A copy of an item**: Ctrl+D, „Make a copy” at the bottom of the details or ☰ → Copy the selected item makes a copy with all the fields and the picture, with „(copy)” added to the name, opened with the name ready to change. With several items selected, each gets a copy and the copies stay selected. Undo removes them.

## [0.4.0] - 2026-12-11

### Added
- **Several items at once**: Ctrl+click, Shift+click, Shift+↑/↓ or Ctrl+A select several items in the list. On the right, a panel changes them all in one go (category, subcategories, location, state, extra tags; only the fields you touch change) or deletes them. Undo brings them back.
- **Labels by category**: QR code labels can now be printed by location or by category (each category with its subcategories and how many of each; items without a subcategory appear by name). Right-clicking a category or subcategory on the left has „Print the category's label…”.
- **Collapsible categories**: on the left, categories with subcategories are collapsed, with an arrow. Picking a category opens it and closes the others; the arrow, ← and → (or + and −) open and close one without changing the selection.

### Changed
- **Ctrl+Z** undoes the last deletion or the last big change (an import, a change of several items, tidying), not only the last deleted item.
- A single click in the list only selects the item; a double click or Enter goes to its details, as before with Enter.
- The list is faster with many pictures: thumbnails are read once and remembered.
- The code of the main window is split into smaller files, with no clippy warnings left.
- The main menu no longer repeats „Search for an item” and „Add a new item”: the search bar and the „+” button are always in the header (Ctrl+F, Ctrl+N).
- **Simpler labels**: a label now has only the title in large type, centered, a small centered line under it (on a location's label, the categories in it; on a category's label, the locations of its items) and a larger QR code. What is inside, and the location's description, are only in the code.
- **Search is more precise**: words match from the start of a word („ram” no longer finds „Programator”), numbers only as whole numbers („2” no longer finds „2.5” or „250”), and a number followed by its unit is searched together („2 tb”, „2tb” and „2 TB” are the same; „2 tb” no longer finds a 1 TB disk of 2.5"). „2,5” and „2.5” are the same number, and „cutia 1” also finds „Cutia 01”.
- **Contact address**: all ThinkOpen projects now share one address, contact@thinkopen.ro (About → Support questions, the website).

### Fixed
- Long item names are shortened inside the QR code, so a label with many lines stays readable by a phone.
- The QR code says „și încă 33 de bucăți” (with „de”) in Romanian.

## [0.3.0] - 2026-12-05

### Added
- **Export the list, with pictures** (<kbd>Ctrl</kbd>+<kbd>E</kbd>): one ordinary ZIP archive with the whole list and the pictures it uses. Keep it as a backup or take it to another computer.
- **Export as a spreadsheet (CSV)**: the whole list, grouped by location, for LibreOffice or Excel.
- **Export as a list (JSON)**: the whole list, without pictures, in the same form as the `products.json` Ratres keeps it in, for other programs.
- **Import a list** (<kbd>Ctrl</kbd>+<kbd>O</kbd>): an archive made by Ratres, a `products.json` with its `images` folder (such as a list from RootStock), or a CSV spreadsheet, exported by Ratres or made by hand. The spreadsheet's columns are recognised by name, in English or Romanian, in any order; only "Name" is required. In a `products.json`, too, only the name (`produs`) is required now. The docs show the exact format of each file, with examples. When you already have items, Ratres asks whether to add the imported ones or to replace your list; either way, you can undo right after.
- **Print the list** (<kbd>Ctrl</kbd>+<kbd>P</kbd>): what the list shows (everything, a category, a location or the search results), grouped by location, with the category, the state and the quantity. The print window can also save it as a PDF.
- **Find mistakes and suggest categories** (<kbd>Ctrl</kbd>+<kbd>T</kbd>, ☰ → Tidying and locations): locations that look like typos of others ("Curtia 02" next to "Cutia 02") are offered for merging, and items without a category get a suggested one, learned from the items that have one (or, for a new list, from common hardware words). Each change can be undone.
- Tidy up also finds items whose category is the name of a location (such as "Box 2") and moves it to Location; such categories are no longer used to suggest categories.
- **A location's name and description** (right-click it on the left, or <kbd>Shift</kbd>+<kbd>F2</kbd>): a new name renames it, the name of an existing location merges the two. The optional description ("old laptop parts") shows above the list, on the label and in its QR code. It is kept in `locations.json` next to the list, and the archive export carries it.
- **Box labels with a QR code** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd>, ☰ → Print, or right-click a location): eight labels on an A4 page, each with the location's name, a QR code with a short summary of what is inside (kinds of items and pieces) and the same summary in plain text. Any phone camera reads it, without an app and without the internet.
- **Rename categories and subcategories** too: right-click them on the left (or Shift+F2). A name that already exists merges the two; it can be undone.
- **Several subcategories per item**, separated by commas ("SSDs, NVMe"): the item shows under each of them on the left, and labels count it under each.
- Commands that have nothing to work on say what to do first (pick a location, nothing to bring back) instead of doing nothing.
- **The menu is grouped by theme**, as in Lanruj, with names that say what each command does: Tidying and locations, Print, Import and export, Window, Help, Quit Ratres; every command shows its key.
- **Keyboard**: every command has a key (Ctrl+T tidy, Ctrl+Shift+P labels, Ctrl+Shift+E CSV, Ctrl+Shift+J JSON, Shift+F2 location, F11 maximize, Shift+F11 full screen, F1 documentation, Ctrl+Q quits as in Lanruj); Shift+F10 or the Menu key opens the right-click menu of the entry selected on the left. The keyboard shortcuts window lists them all.

## [0.2.1] - 2026-12-05

### Fixed
- **Searching for a whole location finds only that location**: "box 2" shows what is in Box 2, and "ram box 2" only the memory in it. Before, every word matched anywhere, so the "2" also found "2 TB", "250 GB" and "2 m". Locations of a single word ("Drawer") are still searched as ordinary words.
- **English quotation marks in English**: the search title and the message after deleting an item used Romanian quotes („…”) in English too.

## [0.2.0] - 2026-12-05

### Added
- **A new window** (libadwaita, following the system's light or dark style): categories and locations on the left, each with its count; the items in the middle, with a small picture, location, category, quantity and state; the selected item's details on the right, edited in place and saved by themselves, without a Save button.
- **Pictures** chosen with a button or dropped onto the picture area.
- **Undo after deleting**: a message with Undo (Ctrl+Z) appears after every deletion.
- **Keyboard first**: Ctrl+N new item, Ctrl+F search, Enter for the first result, F2 to edit, Esc back to the list, Delete, Ctrl+Z, Ctrl+1…9 for the categories, F10 for the menu and Ctrl+? for all the shortcuts, in a searchable window.
- **Romanian and English**, following the system's language.
- **About Ratres**, with the website (ratres.thinkopen.ro) and the support address (ratres@thinkopen.ro).
- **Packages**: a Flatpak in the [ThinkOpen Flatpak repository](https://flatpak.thinkopen.ro/), with automatic updates, and an AppImage that runs on Debian 13, Ubuntu 24.04, Fedora, openSUSE Leap 16, Arch and newer, and adds itself to the applications menu.
- **A new icon**: a wooden cabinet with its lower drawer pulled open (the name is "sertar", Romanian for *drawer*, written backwards), plus a symbolic variant.

- **New fields for every item**: category and subcategory, quantity, state (new, used, broken, to repair, to sell) and notes. Older `products.json` files load unchanged; the box becomes the item's location.
- **Better search**: without diacritics or capital letters ("sertar" finds "Sertăraș"), across name, location, category, tags and notes; several words must all match, in any order ("ddr4 laptop" finds only the laptop memory).

### Changed
- **New name: Ratres** (from RootStock), with the application id `io.github.ThinkRoot99.Ratres` and a project of its own, with git history from here on.
- **Data in `~/.ratres`**, the same for every package, instead of next to the program (portable mode) or in the Flatpak's private folder.
- **A separate development build**: anything built from source without `RATRES_PACHET=1` has its own id (`io.github.ThinkRoot99.Ratres.Devel`) and its own data folder, so it never touches the real data.
- **Flatpak recipe** on the GNOME 51 runtime, like the other ThinkOpen apps.

### Removed
- The portable `dist/` folder and its build script: the packages (Flatpak, then AppImage) replace it.
- The old window, with its toolbar and the separate Add/Edit dialog.

## [0.0.2] - 2026-07-13 (as RootStock)

### Added
- **Rewritten in Rust and GTK 4**, under the name RootStock, for a native look that follows the desktop's theme and its light or dark mode.
- **Items** with a name, a box, tags and a picture; add, edit, delete, and search by name, box or tag.
- **Stable ids** for every item, so editing or deleting after a search always acts on the right one.
- **Pictures copied next to the data**, and removed when no item uses them any more.
- **Safe saving**: a new `products.json` replaces the old one only when it is complete, with a backup used if the file is ever damaged.
- **Keyboard shortcuts**: Ctrl+N to add, Ctrl+F to search, Enter to edit, Delete to remove, arrows to move through the list.
- **A Flatpak package**, as an alternative to the portable folder.
- **Tests** for saving, searching and handling pictures.

### Changed
- **Data moved to JSON** from the Java version's file; all 93 items were brought over and checked.

## [0.0.1] - 2025-04-18 (as ProductApp)

### Added
- **The first version**, in Java Swing, under the name ProductApp: a list of IT products and the boxes they are kept in.
