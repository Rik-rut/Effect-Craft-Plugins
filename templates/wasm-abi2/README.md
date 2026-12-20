# __NAME__

__DESCRIPTION__

- **Effect ID:** `__ID__`
- **Category:** `__CATEGORY__`
- **Type:** WebAssembly Effect Plug-in (ABI 2 — Temporal / Neighbouring Frames)
- **License:** `MIT OR Apache-2.0`

## Build & Test

```powershell
# From repository root:
.\tools\build.ps1 -Name __SLUG__
.\tools\test.ps1 -Name __SLUG__
.\tools\catalog-check.ps1 -Name __SLUG__
```

Or standalone inside this folder:

```powershell
cargo test
cargo build --release --target wasm32-unknown-unknown
```
