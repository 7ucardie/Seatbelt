# Seatbelt

Is this Mac's own protection on, and what is open: Rust (edition 2024), for macOS, part of the
[Patina](https://github.com/7ucardie/Patina) suite. A library with a window (`seatbelt`, and
`App::embedded` for Patina) and `seatbelt-cli`.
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

- Code by [ponytail](https://github.com/DietrichGebert/ponytail): the smallest change that fully solves the task.
  In this order: leave it out, reuse what is here, std or macOS itself, a crate already in Cargo.toml, and only
  then new code. No new dependency for a few lines, no option or abstraction nobody asked for; deleting beats
  adding. Never cut checks on input from outside, errors that would lose data, security, accessibility or tests.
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
- The window never waits: asking runs on a thread of its own and answers over a channel. A state is a word,
  never a color. Embedded it never sets visuals; Patina owns the look. The inspector's buttons and the Fact
  menu are built from `actions_for`, and an action is a line there; none changes a setting. A new fact
  goes under a heading in `GROUPS`.
- `App::embedded`, `logic`, `ui`, `menus`, `menu_action`, `take_links` (and the `Link` it returns) and
  `show_search` are what Patina builds against: change them together with Patina. src/menu.rs keeps the
  other apps' menu types field for field.
- src/suite.rs is the Patina suite as an app on its own shows it, the same file in every app: change
  it in all of them at once. Its window and entry are only in the standalone window, never embedded.
- Patina's Publish apps puts the latest release on crates.io as `patina-seatbelt`. Don't tag or release
  unless asked.
- Comment only the why. Update README.md when a fact, an action, a flag or the JSON changes.
