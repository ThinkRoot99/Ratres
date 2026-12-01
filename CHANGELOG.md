# Changelog

All notable changes to Ratres are listed here, newest first.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Versions before 1.0 are development versions.

## [Unreleased]

### Changed
- **New name: Ratres** (from RootStock), with the application id `io.github.ThinkRoot99.Ratres` and a project of its own, with git history from here on.
- **Data in `~/.ratres`**, the same for every package, instead of next to the program (portable mode) or in the Flatpak's private folder.
- **A separate development build**: anything built from source without `RATRES_PACHET=1` has its own id (`io.github.ThinkRoot99.Ratres.Devel`) and its own data folder, so it never touches the real data.
- **Flatpak recipe** on the GNOME 51 runtime, like the other ThinkOpen apps.

### Added
- **A new icon**: a wooden cabinet with its lower drawer pulled open (the name is "sertar", Romanian for *drawer*, written backwards), plus a symbolic variant.

### Removed
- The portable `dist/` folder and its build script: the packages (Flatpak, then AppImage) replace it.
