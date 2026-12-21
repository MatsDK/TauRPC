---
"taurpc": minor
---

Upgrade to Specta `2.0.0-rc.29` and build procedure metadata in TauRPC instead of Specta's removed `specta::function` API.

Breaking changes:

- Bump your own Specta dependencies to match, because TauRPC pins an exact version:
  ```toml
  specta = { version = "=2.0.0-rc.29", features = ["derive"] }
  specta-typescript = "0.0.16"
  ```
  Specta rc.29 renames its third-party feature flags (`uuid` → `uuid1`, `chrono` → `chrono04`, ...). See the [Specta release notes](https://github.com/specta-rs/specta/releases/tag/v2.0.0-rc.29).
- The minimum supported Rust version is now 1.95, which Specta rc.29 requires.
- `TauRpcFunction::function` is now a `taurpc::Function` instead of `specta::datatype::Function`, without `asyncness()` or `deprecated()`. This only affects code that implements `Exportable` by hand.
- The generated `Result<T, E>` type now matches what serde writes, `{ Ok: T } | { Err: E }`, instead of `{ ok: T, err: E }`. Procedure return types use `TauRpcResult` and are unchanged.

Fixes:

- A procedure that takes or returns a `#[deprecated]` type no longer triggers `deprecated` warnings from the generated code.
