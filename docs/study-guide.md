# Studying with Oxide

[Installation](../README.md#install-on-macos) · [Build from source](../README.md#build-from-source)

## Starting Linux

Oxide starts Debian automatically using the Lima executable and image in the app. A new workspace starts empty. Click **Terminal** to show Bash below the editor. After shutdown, select **Start Debian** to restart Linux. If you type `exit` in Bash, choose **Reconnect terminal**. Closing Oxide shuts down Debian and keeps its disk at `~/.oxide-lima/linux`. **Reset Linux** permanently erases that disk after confirmation. The next boot uses the included image.

## Reader and editor

- Select the moon or sun in the toolbar to switch reading modes. In **Settings → Appearance**, choose **System** to follow macOS. Oxide remembers your choice.

- Use **Contents** (⌘K) to search by section number, title, or text. Start with **1.2 Hello, World!** to try your first program. **3.1 Variables and Mutability** demonstrates an intentional compiler error.
- Type directly into the empty Rust tab. **⌘S** opens a path prompt the first time you save. Oxide keeps an unnamed draft between sessions. Saved files open in tabs and autosave to Debian.
- Select **Practice** beside a listing to start with blank exercise files. Supporting Cargo manifests are provided unless the manifest itself is part of the exercise. Previously saved work is kept.
- Type a variable name and a dot to see method suggestions. Press Tab to accept or Ctrl+Space to request them. Hover over a symbol to see its documentation.
- Select **Rust analysis** or the issue count at the bottom of the editor. Click a diagnostic to jump to the line. The analyzer runs in Debian even before installing a compiler. After installing Rust, choose **Issues → Restart** to reload the project. Saving a Rust file or Cargo.toml in a Cargo project automatically runs `cargo check` inside Debian. If prompted, review the project before trusting its dependencies.
- Open **Files** (⌘B) to browse `~/workspace`. Right-click a folder to create an entry. Use ⌘-click or ⇧-click to select a group, then drag it or use the [file shortcuts](../README.md#manage-files-and-folders). Oxide highlights Rust and TOML in the editor.
- With **Files** focused, use ⌘Z to [recover deleted files](../README.md#recover-deleted-files) or ⇧⌘Z to redo an action. Oxide keeps up to 100 explorer actions across restarts. Resetting Linux erases this history.
- Use **Run** (⌘↵) or the adjacent menu for **Check**, **Build**, **Test**, **Format**, and arguments. During execution, ⌘↵ stops the process. Enter a line of input at the bottom of the terminal or choose **EOF**.
- Files up to 2 MiB of UTF-8 text are editable. Use Bash for symbolic links and binary files. The explorer refreshes every few seconds.
- Use **Terminal** or **Ctrl + backtick** to toggle Bash. Drag the divider to resize it. **⌘J** hides the lower panel. Hiding Bash preserves the shell session and refreshes the active file if there are no pending edits. If the file changed during editing, save your version to a new path or discard your edits and reload. The editor stays on the current file while you read. Selecting a listing opens a project under `~/workspace/practice`.
- Use **Attempts** to inspect and restore snapshots. Restoring the current file keeps a copy in history. The reader footer estimates your position using section word counts and scroll position. Select **Mark as read** to record completion. **Contents** tracks completed sections separately.
- Drag either divider or double-click it to reset. Drag the toolbar to move the window. The red, yellow, and green controls are native macOS buttons.

## Ask Oxide

Select the orange chat button in the lower left. Drag the chat header to move it, or expand the window for longer answers. Minimize it to return to the book. You can also highlight a passage or choose **Ask Oxide** next to a compiler error.

1. In **Settings → Ask Oxide → OpenAI key and model**, enter a personal [OpenAI API key](https://platform.openai.com/api-keys). Choose [GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna) (default), [GPT-6.2 Sol](https://developers.openai.com/api/docs/models/gpt-6.2-sol), or [GPT-6.3 Astra](https://developers.openai.com/api/docs/models/gpt-6.3-astra). Select **Save settings**. Reopen settings and choose **Check access** to see which of these IDs appear in your project’s [model list](https://developers.openai.com/api/reference/resources/models/methods/list). You can also switch models directly in the chat.
2. Select the context row to review the open section and current editor file. Each message includes both, plus any selected passage or explicitly attached compiler diagnostic. The most recent eight successful exchanges in that conversation are included up to 48,000 bytes. Keep secrets out of the editor and questions. Oxide uses the [Responses API](https://developers.openai.com/api/reference/resources/responses/methods/create) with `store` set to `false`. [API billing](https://developers.openai.com/api/docs/quickstart) is separate from ChatGPT.
3. Use **Try in editor** to review code before applying a change. Oxide saves the previous draft in **Attempts**. A suggested snippet never runs automatically.
4. Open **Chat history** from the chat or Settings. Search by first question or section and reopen a conversation. Use the book and code icons on an earlier question to review its original context. Continuing uses the current editor contents. The trash button asks for confirmation before deleting a conversation.

The API key is stored in macOS Keychain. Questions, answers and context snapshots are saved in the local SQLite database. They remain readable offline and may contain private code. Removing the key leaves chat history intact.

## Local data and trust

Your reading position, project drafts, run history, notes, bookmarks, chat history and preferences stay on your Mac. The database is at `~/Library/Application Support/dev.oxide.study/oxide.db`. Quit Oxide before manually copying it for backup. The editor saves directly to Linux. SQLite also retains draft copies and attempts on the Mac. Resetting Linux deletes the VM disk and installed tools but leaves those study records. The database is not a full backup of the VM.

Cargo runs in the directory containing the nearest parent `Cargo.toml`. Build artifacts and files created by programs stay on the Linux disk. Output in the Run panel is limited to 512 KiB per stage.

Install Rust, Cargo and Rustfmt in the Debian terminal. Reading works offline. Uncached crates and network examples require internet. **Build and run trusted code only.** Programs can access your other Linux files and the network. The VM has no shared Mac directories. Explicit listing exports use a Mac folder you choose.
