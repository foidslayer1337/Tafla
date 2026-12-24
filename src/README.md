# Source files

- `main.rs` manages the Win32 message loop, RichEdit controls, keyboard input, tabs and draft recovery.
- `ui.rs` draws the two glass strips and places the native text controls.
- `menu.rs` draws the menu panels and handles pointer capture and keyboard selection.
- `editing.rs` implements line navigation, duplication, statistics and related editor commands.
- `files.rs` handles Unicode decoding, line endings and file replacement.

Run `cargo test --release --locked` from the repository root on Windows.
