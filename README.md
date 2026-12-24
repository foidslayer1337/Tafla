<p align="center"><img src="Tafla.png" width="92" alt="Tafla"></p>

# Tafla

A small, standalone plain-text editor for Windows 11 x64. Built in Rust with Win32, RichEdit and the Desktop Window Manager. The text area stays opaque for contrast. The title bar and status bar use Windows composition. The app has no update service, web runtime or network dependency.

**[Download Tafla for Windows x64](https://github.com/foidslayer1337/Tafla/releases/latest/download/Tafla.exe)** · [Release notes and checksum](https://github.com/foidslayer1337/Tafla/releases/latest) · [Keyboard shortcuts](#keyboard)

![Tafla showing three documents in the English interface](Preview.png)

## Start

Run `Tafla.exe`, drop text files onto the title bar, or pass one or more file paths on the command line. The executable is unsigned. Use the gear button or **Ctrl+,** to change the language, font, zoom and backdrop. Glass and Acrylic use two tint strengths over the Windows transient backdrop. Mica depends on your wallpaper. Solid disables the backdrop. Windows settings may limit transparency.

## Keyboard

| Keys | Action |
| --- | --- |
| Ctrl+N or Ctrl+T | New tab |
| Ctrl+O | Open file |
| Ctrl+S or Ctrl+Shift+S | Save or Save As |
| Ctrl+Tab or Ctrl+Shift+Tab | Next or previous tab |
| Ctrl+W or middle-click a tab | Close tab |
| Ctrl+F or Ctrl+H | Search and replace |
| F3 | Next match |
| Tab in the search bar | Switch between the search field on the left and replacement on the right |
| Enter in the replacement field | Replace the selected match and find the next |
| Esc | Hide search or settings |
| Ctrl+Z or Ctrl+Y | Undo or redo |
| Alt+Z | Toggle word wrap |
| Ctrl+plus, Ctrl+minus, Ctrl+0 | Zoom in, zoom out or reset |
| Ctrl+mouse wheel | Change zoom |

## Files and recovery

Tafla opens UTF-8 with or without a BOM and UTF-16 LE or BE with a BOM. New notes use UTF-8 and CRLF. Existing LF and CRLF files retain their line ending convention. Mixed endings are normalized. Text containing NUL and files larger than 32 MiB are rejected on open. Each tab retains its document and undo history in memory. Loading, saving and draft snapshots are synchronous.

Saves use a temporary file in the destination directory. Tafla checks the file size and modification time before overwriting an open file. It prompts on changes. This check cannot detect every concurrent edit.

Settings and unencrypted recovery drafts are stored in `%LOCALAPPDATA%\Tafla`. A snapshot is scheduled after 1.8 seconds without edits. If the editor stops unexpectedly, a later launch opens available drafts as new unsaved notes. Save them to the desired location. Saving or explicitly discarding a document removes its draft. Recent edits made before a snapshot may be lost.

## Build

Use Rust stable for x64 MSVC, Visual Studio C++ Build Tools and the Windows SDK. If needed, set the RC environment variable to the path of rc.exe.

```powershell
cargo build --release --locked
cargo test --release --locked
cargo clippy --locked --all-targets -- -D warnings
```

The build produces `target\release\Tafla.exe`. The app icon is embedded during linking.
