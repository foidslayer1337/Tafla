<p align="center"><img src="Tafla.png" width="92" alt="Tafla"></p>

# Tafla

A small, standalone plain-text editor for Windows 11 x64. Built in Rust with Win32, RichEdit and the Desktop Window Manager. The text area stays opaque for contrast. The title bar and status bar use Windows composition. The app has no update service, web runtime or network dependency.

**Tafla 0.3.0** · [Download for Windows x64](https://github.com/foidslayer1337/Tafla/raw/refs/heads/main/Tafla.exe) · [Keyboard shortcuts](#keyboard)

![Tafla showing three documents in the English interface](Preview.png)

## Start

Run `Tafla.exe`, drop text files onto the title bar, or pass one or more file paths on the command line. The executable is unsigned. Use the gear button or **Ctrl+,** to change the language, font, zoom and backdrop. Glass and Acrylic use two tint strengths over the Windows transient backdrop. Mica depends on your wallpaper. Solid disables the backdrop. Windows settings may limit transparency.

## Menus

Tafla draws File, Edit, View and the context menus for tabs and document text. Right-click a tab to duplicate it as a new unsaved note. **View → Always on top** keeps the window above other apps for this session. Open and Save As use the Windows file picker.

![File menu](Menu.png)

## Keyboard

| Keys | Action |
| --- | --- |
| F10 or Alt+F, Alt+E, Alt+V | Open File, Edit or View. Alt+P and Alt+W also work for Polish labels |
| Arrow keys, Enter, Esc | Navigate, activate or dismiss a menu |
| Ctrl+Page Up / Page Down | Previous / next tab |
| Ctrl+Shift+C | Copy the current file path |
| Ctrl+D | Duplicate the selection or the current logical line |
| Ctrl+G, then Enter | Jump to a line, counting from 1 and ignoring soft wraps |
| F5 | Insert local date and time in YYYY-MM-DD HH:mm format |
| Ctrl+Shift+I | Count Unicode code points, whitespace-separated words and logical lines in the selection or document |
| Ctrl+N or Ctrl+T | New tab |
| Ctrl+O | Open file |
| Ctrl+S or Ctrl+Shift+S | Save or Save As |
| Ctrl+Tab or Ctrl+Shift+Tab | Next or previous tab |
| Ctrl+W or middle-click a tab | Close tab |
| Ctrl+F or Ctrl+H | Search and replace |
| F3 or Shift+F3 | Next or previous match |
| Ctrl+Shift+T | Reopen the last closed file from disk |
| Ctrl+1 through Ctrl+8 or Ctrl+9 | Select a numbered tab or the last tab |
| Ctrl+Alt+S | Save all modified tabs |
| Tab in the search bar | Switch between the search field on the left and replacement on the right |
| Enter in the replacement field | Replace the selected match and find the next |
| Esc | Hide search, Go to line or settings |
| Ctrl+Z or Ctrl+Y | Undo or redo |
| Alt+Z | Toggle word wrap |
| Ctrl+plus, Ctrl+minus, Ctrl+0 | Zoom in, zoom out or reset |
| Ctrl+mouse wheel | Change zoom |

## Search and close behavior

Use **Aa** to match case, the arrows to move between matches and **Replace all** to change all matches in the current document. One undo restores the original text. The closed-file list remembers up to 16 paths for this session. It cannot restore discarded edits or untitled notes.

Closing the window prompts for each modified tab. Cancel leaves all tabs open, including those marked for discard earlier in the sequence. Changes you explicitly saved before cancelling remain on disk.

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
