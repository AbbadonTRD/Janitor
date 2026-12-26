# Helping with Janitor

You do not have to write code to help. Right now these help most:

- **Try it and say what went wrong.** "Report a problem" at the bottom left in Janitor needs no account.
- **Name programs that are hard to remove.** Tell us in the [Ideas](https://github.com/AbbadonTRD/Janitor/discussions/categories/ideas) which program it is and which window it opened.
- **Read the French and Italian texts.** No native speaker has read them yet. They are in `ui/src/texts`.

## Changing the code

Write into the [Ideas](https://github.com/AbbadonTRD/Janitor/discussions/categories/ideas) first if it is more than a small fix, so that nobody works for nothing. The README says how to build Janitor.

Please run these before you open a pull request, best in a virtual machine. The tests write into the registry and the temporary folder of the PC they run on, though only under names of their own:

```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd ui
npm run check
npx vitest run
npm run build:fixture
npx playwright test
```

A few rules keep Janitor safe:

- Nothing is deleted without a backup that was checked first.
- When it is not clear whom a leftover belongs to, it is shown but not selected.
- No test may touch a program that is really installed.
- A bug gets a test that fails without the fix.
- New texts go into all four languages.
- Please leave out `cargo fmt`, it would rewrite files that have nothing to do with your change.

What you send in comes under the [Apache License 2.0](../LICENSE), like the rest of Janitor.
