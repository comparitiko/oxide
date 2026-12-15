<p align="center">
  <img src="src-tauri/icons/icon.png" width="92" alt="">
</p>
<h1 align="center">Oxide</h1>
<p align="center"><strong>Read The Rust Programming Language and run its examples side by side on macOS.</strong></p>
<p align="center">
  <a href="https://github.com/comparitiko/oxide/releases/download/v1.1.1/Oxide-1.1.1-macos-arm64.zip"><strong>Download 1.1.1 for Apple Silicon</strong></a> ·
  <a href="#install-on-macos">Installation</a> ·
  <a href="#work-in-linux">Linux workspace</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="docs/study-guide.md">Study guide</a>
</p>

Oxide started with a question. What if you could stop halfway through a paragraph, change one line in the example and see what the Rust compiler says, all without losing your place?

The book stays on the left. Write your own code in the editor on the right and open Bash below it when you need it. Close Oxide and come back tomorrow to the same section, scroll position and draft.

![Oxide showing section 3.1 beside a modified Rust program. Adding mut lets the program print 5 and then 6.](docs/images/workspace.png)

> [!NOTE]
> The published **1.1.1** download predates the integrated Linux workspace. [Build from source](#build-from-source) to use Debian, the file explorer, live Rust analysis and automatic Cargo checks described below.

## Install on macOS

The download is for **Apple Silicon Macs running macOS 13 Ventura or later**. The English book is included. You can read all 111 sections offline without installing Rust or setting up an OpenAI account.

1. Download [Oxide 1.1.1 for Apple Silicon](https://github.com/comparitiko/oxide/releases/download/v1.1.1/Oxide-1.1.1-macos-arm64.zip) from [GitHub Releases](https://github.com/comparitiko/oxide/releases/tag/v1.1.1).
2. Open the ZIP in Finder, then drag **Oxide.app** into **Applications**.
3. Launch **Oxide** from Applications.

> [!IMPORTANT]
> This build is ad hoc signed and **has not been notarized by Apple**. If macOS blocks the first launch because it cannot verify the developer, check the download source. If you trust this copy, open **System Settings → Privacy & Security → Open Anyway** after the first launch attempt. See [Apple’s guide to opening apps safely](https://support.apple.com/en-us/102445). You can also [build from source](#build-from-source).

<details>
<summary>Verify the download with SHA-256</summary>

Download the [checksum file](https://github.com/comparitiko/oxide/releases/download/v1.1.1/Oxide-1.1.1-macos-arm64.zip.sha256) into the same folder as the ZIP. If both files are in Downloads, run the following in Terminal.

```sh
cd ~/Downloads
shasum -a 256 -c Oxide-1.1.1-macos-arm64.zip.sha256
```

The result should end in `OK`. If verification fails, discard the download.

</details>

## Work in Linux

When you launch a build from this repository, Oxide starts Debian 13 automatically. The app bundles Lima 2.3.1 and the ARM64 disk image, so the first boot works offline. Allow extra time for the first launch while Oxide creates the VM. It uses Apple Virtualization, two CPUs, 2 GiB of RAM and a 10 GiB sparse disk.

The editor, **Files** and Bash share `/home/oxide/workspace` in Debian. The workspace starts empty. Choose how to begin.

- **Write a file.** Type in the blank Rust tab and press **⌘S**. Enter a relative path such as `notes/first.rs`. Oxide creates missing folders and autosaves later edits.
- **Follow the book.** Click **Practice** next to a listing. Oxide creates the project under `~/workspace/practice` the first time you open it. Exercise files start blank. Only supporting Cargo manifests are prefilled. Reopening the listing keeps your work.
- **Use Bash.** Click **Terminal** below the editor or press **Ctrl + backtick**. Try `pwd` and `ls` to see the same files as in **Files**. Press **⌘J** to hide the panel without ending the shell session. The explorer refreshes every few seconds.

The VM has network access and can reach services on your Mac or LAN. Lima runs without shared Mac folders, SSH agent forwarding or automatic port forwarding. Only run code and dependencies you trust. They can read and modify other files in Debian.

### Manage files and folders

Press **⌘B** to open **Files**. Right-click **Workspace** or a folder to create a file or subfolder. Right-click an entry to rename it, cut it, copy it or delete it. You can also rename or delete a file from its editor tab. The editor supports UTF-8 text files up to 2 MiB and highlights Rust and TOML, including `Cargo.toml`. Use Bash for binary files and symbolic links.

| In Files | Action |
| --- | --- |
| ⌘ + click | Add or remove one file or folder from the selection |
| ⇧ + click or ⇧ + ↑ / ↓ | Select a range of visible entries |
| ⌘A | Select all visible entries |
| ⌘C / ⌘X | Copy or cut the selection to Oxide’s internal file clipboard |
| ⌘V | Paste into the selected folder, or beside the selected file |
| ⌘⌫ | Review the selected paths and confirm deletion, including folder contents |
| ⌘Z / ⇧⌘Z | Undo or redo one explorer action |
| Escape | Cancel a drag or clear the selection and file clipboard |

To move a group, drag any selected entry onto the destination. Hold over a closed folder to expand it or drop onto **Workspace** to move to the root. Open tabs follow moved files. A selected folder already includes its children. Copies receive unique names when necessary. Moving stops if another entry occupies a destination.

### Recover deleted files

With **Files** focused, press **⌘Z** or right-click and choose **Undo in Files**. Oxide restores deleted files and folders to their original paths. If a path is occupied, move the conflicting entry in Bash and retry. Press **⇧⌘Z** to redo the action.

Oxide keeps the last **100 explorer actions** and recoverable contents in `~/.oxide-explorer` inside Debian across restarts. Creating, renaming, moving, copying and deleting each count as one step, even for a group. A new explorer operation clears the redo history. Text edits have their own undo history in the editor. Commands run in Bash are outside the explorer history.

### Storage and reset

Closing Oxide normally shuts down Debian. The Linux disk and installed packages persist under `~/.oxide-lima/linux` on your Mac. Oxide also saves study records, including drafts and attempts, in a local SQLite database. See the [study guide](docs/study-guide.md) for storage and backup details.

> [!WARNING]
> **Reset Linux → Erase Linux** permanently removes the VM, projects, installed tools and explorer history. The next boot creates a clean VM. Export any practice listings you want to keep with **Run → Export listing to Mac…** before resetting.

## Write and check Rust

### Live analysis

Oxide includes [rust-analyzer](https://github.com/rust-lang/rust-analyzer/releases/tag/2026-12-14) and the standard library sources from Rust 1.100.1. On first use, Oxide unpacks them inside Debian outside the workspace. The compiler and Cargo are optional installs. The unnamed buffer and standalone Rust files use a [single-file project](https://rust-analyzer.github.io/book/non_cargo_based_projects.html).

Type to see completions, press **Tab** to accept a suggestion or **Ctrl + Space** to request one. Click **Rust analysis** or the issue count to see diagnostics while you type. Select a diagnostic to jump to its source. Live analysis disables build scripts and procedural macros.

### Set up Rust to run examples

1. Open **Terminal** in Oxide and run `sudo apt update && sudo apt install build-essential`.
2. Follow the book’s Linux installation steps for [rustup](https://rust-lang.org/tools/install/). Verify the installation with `rustc --version` and `cargo --version` in Debian.
3. Choose **Issues → Restart** to reload the project. Run, Check, Build, Test, Format and compiler explanations use the toolchain inside Debian.

To start your own project, run `cargo new hello` in `~/workspace`. Press **⌘B**, open `hello/src/main.rs` and press **⌘↵** to run it. Oxide uses the nearest parent `Cargo.toml`.

### Automatic compiler checks

Saving a Rust file or `Cargo.toml` in a Cargo project runs `cargo check --all-targets --keep-going` in Debian. Autosave waits for a pause in typing. Press **⌘S** to check immediately. Projects with dependencies may ask you to trust them first because Cargo can run build scripts.

Open **Issues** to review compiler errors and warnings across files alongside live diagnostics. Select an issue to open the corresponding file and line. Background checks do not add entries to **Attempts**.

## Your first experiment

1. Press **⌘K**, search for **3.1 Variables and Mutability**, and choose **Practice** on the first listing. Type the example yourself in the empty file.
2. Press **⌘↵**. The compiler points to `x = 6;` with error `E0384`. The book deliberately starts with a program that fails.
3. Change `let x = 5;` to `let mut x = 5;` and run it again. The **Output** panel now prints the values `5` and `6`.
4. Open **Attempts** to compare the two runs or restore a previous draft.

![The original example in dark mode with the expected compile error, the underlined assignment and Rust’s diagnostic in the terminal.](docs/images/practice.png)

The book has **667 links to editable examples**. Use **⌘B** to browse Linux files. Open the Run menu to export the current exercise files to a chosen Mac folder. The menu beside **Run** offers **Check**, **Build**, **Test** and **Format**. You can also provide command-line arguments and type input into a running program.

Bookmark a section, write a note or mark it as read. **Contents** keeps track of completed sections. The percentage in the footer estimates your position in the book.

## Ask Oxide

When you get stuck, open the orange chat button in the lower left. For example, in chapter 4 you can ask why an assignment moves a `String` while an integer of type `i32` can still be used.

![Ask Oxide next to the ownership chapter, a String move in main.rs and compiler error E0382. The context bar shows both the section and the file.](docs/images/ask-oxide.png)

Chat is optional. Add your own [OpenAI API key](https://platform.openai.com/api-keys) in **Settings → Ask Oxide → OpenAI key and model**. Choose a model, save your settings and use **Check access** to check which models your account lists. [OpenAI API usage is billed separately from ChatGPT](https://developers.openai.com/api/docs/quickstart).

- **Before you send**, select the context row to review the current book section and active editor file. Each question sends both to OpenAI, along with recent conversation history and any attached selection or compiler error. Keep secrets out of the code and messages.
- **After you send**, the conversation and its context are saved locally. Reopen it from **Chat history**. You can review suggested code before applying it.
- The API key lives in **macOS Keychain**. Your study session and chats live in SQLite on your Mac. See the [study guide](docs/study-guide.md) for storage paths, backups and controls.

## Build from source

Oxide uses Tauri 2, Rust, Svelte, TypeScript, CodeMirror and SQLite. On an Apple Silicon Mac, install [Rust for macOS](https://rust-lang.org/tools/install/) and Xcode command line tools for the desktop build, [Node.js 24](https://nodejs.org/en/download) and [pnpm 12](https://pnpm.io/installation). The book catalog is already in the repository.

```sh
git clone https://github.com/comparitiko/oxide.git
cd oxide
pnpm install --frozen-lockfile
pnpm app --target aarch64-apple-darwin
open src-tauri/target/aarch64-apple-darwin/release/bundle/macos/
```

The build hook runs `pnpm vm:prepare` automatically. It fetches pinned, checksum-verified Lima sources, vendored modules, a local Go toolchain, Debian image, Linux rust-analyzer binary and Rust library sources into `src-tauri/target`. This requires internet on the build machine once. The helper is built for macOS 13+ and signed with Lima’s virtualization entitlements. Only the resulting runtime, notices, template and Debian image are packaged. See [runtime.mjs](scripts/runtime.mjs) for versions and hashes.

Drag the resulting **Oxide.app** to Applications. To run the desktop app in development, use `pnpm dev:app`.

<details>
<summary>Run checks or regenerate the book</summary>

```sh
pnpm check
node scripts/check-book.mjs
node scripts/check-languages.mjs
node scripts/check-moves.mjs
node scripts/check-saves.mjs
cargo test --manifest-path src-tauri/Cargo.toml --release --locked
```

To test a packaged VM from a clean temporary home, run the following after building. It verifies the signatures, dynamic libraries, macOS deployment target and Debian checksum, then checks creation, persistence, group file operations, undo and redo, real analyzer completions, diagnostic updates, shutdown, restart and reset. Set `OXIDE_TEST_RUST=1` to also install the toolchain inside the disposable VM and run the Cargo checks. This extra pass requires network access.

```sh
pnpm vm:check src-tauri/target/aarch64-apple-darwin/release/bundle/macos/Oxide.app
```

To rebuild the included catalog from the pinned upstream revision, start at the repository root with no existing `.upstream-book` directory.

```sh
git clone https://github.com/rust-lang/book.git .upstream-book
git -C .upstream-book checkout --detach c976903459e37407cfa6964530ea3469957b3549
pnpm book
node scripts/check-book.mjs
```

</details>

## Credits and license

Oxide is an independent learning project by [comparitiko](https://github.com/comparitiko). The application code is licensed under [Apache-2.0](LICENSE).

*The Rust Programming Language* is by Steve Klabnik, Carol Nichols, Chris Krycho and the Rust community. Oxide adapts the [upstream text, listings and illustrations](https://github.com/rust-lang/book/tree/c976903459e37407cfa6964530ea3469957b3549) for offline study. The book retains its [MIT](licenses/rust-book/LICENSE-MIT) or [Apache-2.0](licenses/rust-book/LICENSE-APACHE) licensing. See [NOTICE](NOTICE) for attribution and changes.
