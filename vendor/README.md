# Vendored crates

## nusb 0.2.9

`vendor/nusb` is the published [nusb](https://crates.io/crates/nusb) 0.2.9
crate (pure-Rust USB access, by Kevin Mehall, MIT OR Apache-2.0; see its
`LICENSE-MIT` and `LICENSE-APACHE`), extracted unchanged from crates.io with
**one** exception: the macOS dependency requirement

```toml
core-foundation = "0.10.1"   # published
core-foundation = "0.10.0"   # here (in Cargo.toml and Cargo.toml.orig)
```

Why: `gpui` 0.2.2 pins `core-foundation = "=0.10.0"`, and every nusb 0.2.x
release asks for `^0.10.1`, so Cargo can't resolve both in one workspace.
nf-mtp needs nusb (directly for device discovery, and through `mtp-rs`).
core-foundation 0.10.1 only modernised syntax (`core::ffi::c_void`, elided
lifetimes) and added nothing nusb uses, so nusb builds and works unchanged
against 0.10.0.

The root `Cargo.toml` wires it in with

```toml
[patch.crates-io]
nusb = { path = "vendor/nusb" }
```

and excludes `vendor/` from the workspace members.

Notes:

* Cargo treats a patched path crate as local code, so nusb's own compiler
  warnings (one `dead_code` warning on macOS) show up in builds. They come from
  upstream; don't fix them here. `cargo clippy -- -D warnings` only denies
  warnings in workspace members and is unaffected; a global
  `RUSTFLAGS="-D warnings"` would trip over it.
* Remove the patch and this folder as soon as gpui allows core-foundation
  0.10.1 or newer, or nusb allows 0.10.0.
* To update: extract the new release's `.crate` file here, make the same
  one-line change, and keep the version mtp-rs accepts.
