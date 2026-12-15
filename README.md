<p align="center">
  <img src="src-tauri/icons/icon.png" width="92" alt="">
</p>
<h1 align="center">Oxide</h1>
<p align="center"><strong>Read The Rust Programming Language and run its examples side by side on macOS.</strong></p>
<p align="center">
  <a href="https://github.com/comparitiko/oxide/releases/download/v1.1.1/Oxide-1.1.1-macos-arm64.zip"><strong>Download for Apple Silicon</strong></a> ·
  <a href="#install-on-macos">Installation</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="docs/study-guide.md">Study guide</a>
</p>

Oxide started with a question. What if you could stop halfway through a paragraph, change one line in the example and see what the Rust compiler says, all without losing your place?

The book stays on the left. Your editable copy and a terminal sit on the right. Close Oxide and come back tomorrow to the same section, scroll position and draft.

![Oxide showing section 3.1 beside a modified Rust program. Adding mut lets the program print 5 and then 6.](docs/images/workspace.png)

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

### Set up Rust to run examples

If you already use Cargo on this Mac, you can skip to [your first experiment](#your-first-experiment). Otherwise, install the [Apple Command Line Tools](https://v2.tauri.app/start/prerequisites/) from Terminal and wait for the installer to finish.

```sh
xcode-select --install
```

Install the stable Rust toolchain using [rustup](https://rust-lang.org/tools/install/). Accept the default installation, then open a new Terminal window and check the tools.

```sh
rustc --version
cargo --version
rustfmt --version
```

Reopen Oxide and check **Settings → Local toolchain**. If detection fails, run `dirname "$(command -v cargo)"` in Terminal and paste the resulting path into **Rust bin directory**. Select **Use directory**.

> [!NOTE]
> Cargo runs locally with your macOS user permissions. Only run code and dependencies you trust. Examples that download crates or access the network need an internet connection.

## Your first experiment

1. Press **⌘K**, search for **3.1 Variables and Mutability**, and open the first listing in the editor.
2. Press **⌘↵**. The compiler points to `x = 6;` with error `E0384`. The book deliberately starts with a program that fails.
3. Change `let x = 5;` to `let mut x = 5;` and run it again. The terminal now prints the values `5` and `6`.
4. Open **Attempts** to compare the two runs or restore a previous draft.

![The original example in dark mode with the expected compile error, the underlined assignment and Rust’s diagnostic in the terminal.](docs/images/practice.png)

The book has **667 links to editable examples**. Use **⌘B** to switch project files or export a Cargo project. The menu beside **Run** offers **Check**, **Build**, **Test** and **Format**. You can also provide command-line arguments and type input into a running program.

Bookmark a section, write a note or mark it as read. **Contents** keeps track of completed sections. The percentage in the footer estimates your position in the book.

## Ask Oxide

When you get stuck, open the orange chat button in the lower left. For example, in chapter 4 you can ask why an assignment moves a `String` while an integer of type `i32` can still be used.

![Ask Oxide next to the ownership chapter, a String move in main.rs and compiler error E0382. The context bar shows both the section and the file.](docs/images/ask-oxide.png)

Chat is optional. Add your own [OpenAI API key](https://platform.openai.com/api-keys) in **Settings → Ask Oxide → OpenAI key and model**. Choose a model, save your settings and use **Check access** to check which models your account lists. [OpenAI API usage is billed separately from ChatGPT](https://developers.openai.com/api/docs/quickstart).

- **Before you send**, select the context row to review the current book section and active editor file. Each question sends both to OpenAI, along with recent conversation history and any attached selection or compiler error. Keep secrets out of the code and messages.
- **After you send**, the conversation and its context are saved locally. Reopen it from **Chat history**. You can review suggested code before applying it.
- The API key lives in **macOS Keychain**. Your study session and chats live in SQLite on your Mac. See the [study guide](docs/study-guide.md) for storage paths, backups and controls.

## Build from source

Oxide uses Tauri 2, Rust, Svelte, TypeScript, CodeMirror and SQLite. On an Apple Silicon Mac, install the [Rust tools above](#set-up-rust-to-run-examples), [Node.js 24](https://nodejs.org/en/download) and [pnpm 12](https://pnpm.io/installation). The book catalog is already in the repository.

```sh
git clone https://github.com/comparitiko/oxide.git
cd oxide
pnpm install --frozen-lockfile
pnpm app --target aarch64-apple-darwin
open src-tauri/target/aarch64-apple-darwin/release/bundle/macos/
```

Drag the resulting **Oxide.app** to Applications. To run the desktop app in development, use `pnpm dev:app`.

<details>
<summary>Run checks or regenerate the book</summary>

```sh
pnpm check
node scripts/check-book.mjs
cargo test --manifest-path src-tauri/Cargo.toml --release --locked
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
