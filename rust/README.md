# Thai Keyboard Visualiser — Rust app (Windows and macOS)

The cross-platform version of the Thai Keyboard Visualiser, in progress.
It shares one core and one renderer between Windows and macOS, with a thin
layer for each operating system. The design is in
[`docs/superpowers/specs/2026-11-17-rust-cross-platform-design.md`](../docs/superpowers/specs/2026-11-17-rust-cross-platform-design.md).

Run the tests from this folder with:

```
cargo test
```
