# Local File Organizer

**Turn a messy Downloads folder into tidy ones. See every change first, and undo it any time.**

**[Try the demo with made-up files](https://local-file-organizer.vercel.app)**, or [download the app](https://github.com/Fhiroj93/local-file-organizer/releases/latest).

A small desktop app (and command line tool) for Windows, macOS and Linux. Your files never leave your computer: there is no account, no cloud and no network access.

![Preview of a clean-up](docs/tidy-up.png)

## What it does

- **Sorts by meaning, not just file type.** `AWS_Certificate.pdf` goes to Certificates, `INV-2026-014.pdf` to Invoices and `OS lecture 7.pdf` to Study materials. Each file shows the reason.
- **Shows the plan first.** Untick files, or send one to a different folder, before anything moves.
- **Undoes a whole clean-up**, even after a restart or a crash.
- **Finds identical files** by comparing contents (SHA-256). Extra copies go to the Recycle Bin, and one always stays.
- **Shows what fills your disk:** by type, largest files, and files untouched for over a year.
- **Follows your rules:** match by type, name, size or age, then move, rename or leave alone. Example: `Work/Contracts/{year}`.
- **Keeps a folder tidy** while the app is open. New files wait an hour first, so a fresh download stays where you expect it.

![Storage view](docs/storage.png)

## Safety

This app moves people's files, so these promises come first. Each one has tests in [`crates/core/tests/safety.rs`](crates/core/tests/safety.rs).

| Promise | How |
|---|---|
| Nothing moves without your approval | Preview only reads. Keep tidy is off until you turn it on. |
| Nothing is overwritten | The new name is claimed before the move. A clash becomes `photo (2).jpg`. |
| Nothing is permanently deleted | Duplicates go to the Recycle Bin or Trash, after both copies are compared again. |
| Undo survives a crash | Each move is written to a journal on disk before it happens. |
| Your system is off limits | System folders and the top of your home folder are refused. |
| Projects stay whole | Folders with `.git`, `package.json`, `Cargo.toml` and similar are left alone, as are hidden files and unfinished downloads. |

## Install

Download an installer from the Releases page of this repository. The installers are not code-signed, so Windows SmartScreen or macOS Gatekeeper shows a warning the first time. If you would rather not trust a download, build it yourself.

### Build it yourself

1. Install [Node.js](https://nodejs.org) 22 or newer and [Rust](https://rustup.rs).
2. Install the [Tauri requirements](https://tauri.app/start/prerequisites/) for your system. On Windows that is the Microsoft C++ Build Tools.
3. Run:

```bash
npm install
npm run dev      # run it
npm run build    # make an installer in target/release/bundle
```

To work on the interface only, `npm run dev:web` opens a demo in the browser with made-up files. It needs no Rust.

## Command line

```bash
cargo install --path crates/cli

tidy preview ~/Downloads      # show the plan, change nothing
tidy run ~/Downloads          # ask, then move
tidy undo                     # put the latest clean-up back
tidy duplicates ~/Downloads
tidy storage ~/Downloads
tidy watch ~/Downloads        # keep it tidy until Ctrl+C
```

`preview` and `duplicates` accept `--json`. The app and the command line share the same rules and history.

## How it is built

```
crates/core   All file logic. No interface code. Start here.
crates/cli    The "tidy" command.
src-tauri     Desktop window. Passes requests to crates/core.
src           Interface in React and TypeScript.
```

To recognise more files, edit the two tables at the top of [`crates/core/src/classify.rs`](crates/core/src/classify.rs) and add an example to the test below them.

Settings and history are stored in `%LOCALAPPDATA%\local-file-organizer` on Windows, `~/Library/Application Support/local-file-organizer` on macOS and `~/.local/share/local-file-organizer` on Linux.

## Limits

- Sorting uses names and types. It does not read the text inside documents.
- Moving a file can break a shortcut or a program that expects it in the old place. Undo fixes that.
- Keep tidy works only while the app is open.

## License

[MIT](LICENSE)
