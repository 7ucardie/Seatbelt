# Seatbelt

Is this Mac's own protection on, and what is open: Rust (edition 2024), for macOS, part of the
[Patina](https://github.com/7ucardie/Patina) suite. A library and `seatbelt-cli`; no window yet.
The design and what comes next are in docs/DESIGN.md.

## Checks

Run all three before saying a change works, and quote their result:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

The library builds and its tests pass on Linux too; there every fact is unknown. CI runs the checks on
macOS and Linux and runs the command line once on each.

## Rules

- Seatbelt only reads. It asks macOS's own tools as the user, never with sudo, changes no setting,
  reaches no network and leaves nothing running.
- What could not be read is `Unknown`, never on or off, and never shown as safe. A missing tool, an
  error, a key nobody set and an answer this version does not know are all `Unknown`.
- A list of facts, never a score, a total or a verdict by color. "On" is not "good": each fact's
  sentence says what its state means.
- Every tool's answer has a parser that is a plain function over `&str`, tested on what a Mac really
  answered, word for word (src/tests.rs; the fixtures there say which macOS). A new fact is a parser,
  a fixture from a real Mac, and a call in `facts`: never a guess at what a tool prints.
- `facts` takes the function that runs a tool (`Ask`), so the whole list is tested on a Mac's answers
  without a Mac.
- The ids of the facts and the three states are what other tools read from `--json`: add, never
  rename.
- Not on crates.io yet (`publish = false`): the name `patina-seatbelt` cannot be taken back, so it
  waits for the first release. Don't merge, tag or release unless asked.
- Comment only the why. Update README.md when a fact, a flag or the JSON changes.
