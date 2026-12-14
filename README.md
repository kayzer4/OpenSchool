# OpenSchool

OpenSchool is a cross-platform electronic school diary built with Rust and
the Day UI framework. The primary release target is iOS UIKit; GTK, AppKit,
Material, ArkUI, Qt and XAML backends are kept buildable where the platform
toolchain is available.

## Project layout

- `src/app` — application state, preferences, secure session data and window setup.
- `src/pages` — screen-level flows (`login`, `diary`, `schedule`, `teachers`, `settings`, `pin`).
- `src/components` — UI shared by more than one page.
- `src/ios` — UIKit adapters for behavior Day does not expose.
- `crates/openschool-api` — blocking school API client, authentication and entities.
- `resource` — localized strings, vectors and bundled animations.

## Code organization

- Keep a screen's UI, interaction flow and data adapters under its own
  `src/pages/<screen>/` directory. Move a component to `src/components` only
  when more than one screen imports it.
- Keep interactive login flow in `pages/login/auth.rs`; secure credential
  storage and token refresh belong in `pages/login/session.rs`.
- The diary coordinator owns request generations and publication of complete
  responses. API fetching is isolated in `pages/diary/data/loader.rs`, while
  visible-week and mark loading have dedicated modules.
- UIKit adapters live in `src/ios`. Native hooks must be attached before Day
  layout wrappers, and must document the missing public Day capability they
  bridge.
- Credentials never cross into `day::prefs`; only non-sensitive preferences
  and encrypted, scoped cache data may use it.

## Local checks

Run the same checks used by CI from the repository root:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo check --no-default-features --features gtk --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

To catch feature-gating regressions before platform packaging, run the
backend compile smoke checks as well:

```bash
cargo check --no-default-features --features material --locked
cargo check --no-default-features --features arkui --locked
cargo check --no-default-features --features qt --locked
```

The iOS target additionally requires Xcode and the installed Apple Rust target:

```bash
cargo check --target aarch64-apple-ios \
  --no-default-features --features uikit --locked
```

On this Linux workstation, build a local unsigned device IPA with the installed
`xtool` and Darwin SDK:

```bash
bash scripts/build-ipa-local.sh
```

The artifact is written to `build/OpenSchool-build<N>.ipa`. Pass `--sign` to
sign with the account configured in `xtool`, or `--install` to sign and install
it on the connected iPhone. The script compiles the Rust/Day library, creates a
temporary SwiftPM host for `xtool`, and removes that host after packaging.
Because Linux cannot run Apple's `actool`, it also takes the compiled Day native
asset bundle from the newest prior `OpenSchool-build*.ipa` in `Downloads` (or
from `dist/`). Supply another known-good IPA explicitly with
`--native-assets-ipa PATH` when needed.

## Security boundaries

- Credentials and PIN material are stored through Day's keychain part; they are
  never written to preferences or a plaintext fallback.
- Cached diary data is encrypted and scoped to the current account/school/profile.
- Authenticated API requests are confined to the HTTPS diary origin and do not
  follow arbitrary redirects.
- Attachment downloads are origin-checked, size-bounded and cancelled when the
  session becomes stale.

Device-only behavior — UIKit AutoFill, keyboard transitions, permissions,
biometrics and native sharing — still needs validation on a physical device.

## Release workflow

The GitHub Actions workflows run the quality gate before platform packaging.
Release builds are produced with the pinned `day-cli` version declared in the
workflow files. Update `Day.toml`'s build number only when preparing a release.
