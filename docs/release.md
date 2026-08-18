# Release Pipeline

`.github/workflows/release.yml` builds Windows, macOS and Linux
installers on their native runners (`windows-latest`, `macos-latest`,
`ubuntu-latest` — cross-compiling a native installer format from a
different OS isn't reliably supported by the underlying packaging tools,
so this matrix is required, not a convenience), then attaches them to a
**draft** GitHub Release for a human to review and publish.

It is deliberately runnable today, before any signing certificate exists
— see "Running it unsigned" below — and becomes a fully signed/notarized
pipeline the moment the secrets in this doc are added to the repository
(Settings → Secrets and variables → Actions). Nothing about the workflow
itself needs to change either way; signing is opt-in based on which
secrets are present.

## Cutting a release

1. Bump `version` in `src-tauri/tauri.conf.json` and `package.json` (they
   should always match).
2. Push a tag matching `v*`, e.g. `git tag v0.2.0 && git push origin v0.2.0`.
3. The workflow runs the same checks `ci.yml` does (`verify` job) before
   building anything — a tag on a commit that fails typecheck/lint/tests/
   clippy/fmt never reaches the build matrix.
4. Once the three platform builds finish, review the draft release GitHub
   created (check the asset list, and whether each asset was actually
   signed — see "Verifying what shipped" below) and publish it manually.
   Nothing is published automatically.

`workflow_dispatch` (the "Run workflow" button in the Actions tab) also
triggers it, without needing a tag — useful for testing the pipeline
itself. It still produces a draft release, so it's safe to use before a
real release is ready.

## Secrets needed for full signing

None of these are required for the workflow to run — see "Running it
unsigned" below — but without them the resulting installers will trigger
OS-level warnings (Windows SmartScreen, macOS Gatekeeper) for anyone who
downloads them.

### Windows — Authenticode

| Secret | What it is |
| --- | --- |
| `WINDOWS_CERTIFICATE` | Base64-encoded `.pfx` code-signing certificate. `certutil -encode cert.pfx cert-base64.txt` on Windows, or `base64 -i cert.pfx` elsewhere; strip the `-----BEGIN/END-----` header/footer lines before pasting into the secret. |
| `WINDOWS_CERTIFICATE_PASSWORD` | The `.pfx`'s export password. |

Requires purchasing a code-signing certificate from a CA (e.g. DigiCert,
Sectigo) — an EV certificate additionally skips SmartScreen's reputation
build-up period, a standard (OV) one does not.

### macOS — Developer ID + notarization

| Secret | What it is |
| --- | --- |
| `APPLE_CERTIFICATE` | Base64-encoded `.p12` export of a "Developer ID Application" certificate from an Apple Developer Program membership. |
| `APPLE_CERTIFICATE_PASSWORD` | The `.p12`'s export password. |
| `APPLE_SIGNING_IDENTITY` | The certificate's common name, e.g. `Developer ID Application: Your Name (TEAMID)`. |
| `APPLE_ID` | The Apple ID used to submit the build for notarization. |
| `APPLE_PASSWORD` | An **app-specific password** for that Apple ID (generate at appleid.apple.com — not the account password itself). |
| `APPLE_TEAM_ID` | The 10-character Developer Team ID (Apple Developer → Membership). |

Requires an active Apple Developer Program membership (paid, annual).
Without these, `tauri-action` still produces a `.dmg`/`.app`, ad-hoc
signed by the build tools rather than with a real Developer ID — it will
still trigger Gatekeeper's "unidentified developer" warning and was
never submitted for notarization.

### Linux — no secrets needed

Linux has no OS-level code-signing gate equivalent to SmartScreen/
Gatekeeper for `.deb`/`.rpm`/AppImage packages, so there is nothing to
configure here. The build still runs on `ubuntu-latest` to produce these
formats.

## Launch shortcuts after install

No `tauri.conf.json` configuration was needed for this — verified by
running a real local `npx tauri build` (2026-08-19) and inspecting the
actual generated installer scripts, not just Tauri's docs:

- **Windows, both installer formats** (`.msi` via WiX and `-setup.exe`
  via NSIS — this project's `bundle.targets` is `"all"`, so both are
  produced): a normal interactive install creates a Start Menu shortcut
  unconditionally and a desktop shortcut via a checkbox that defaults to
  **checked** (confirmed by the absence of NSIS's
  `MUI_FINISHPAGE_SHOWREADME_NOTCHECKED` override in the generated
  `installer.nsi`, and by the WiX `main.wxs` including
  `ApplicationShortcutDesktop` as a default-installed component, not an
  opt-in feature). A silent/passive install (`/S` or `/passive`) creates
  the desktop shortcut unconditionally too, since there's no finish page
  to show the checkbox on.
- **Linux**: `.deb`/`.rpm` bundles include a generated `.desktop` entry
  automatically, so the app shows up in the system's application menu
  with no extra config. AppImage does not — that format has no install
  step at all to hook a menu entry into; a user needs something like
  AppImageLauncher to get one, which is a property of the AppImage
  ecosystem generally, not something this project's packaging can fix.
- **macOS**: the `.dmg` is drag-to-`Applications`, Tauri's standard
  default — there's no "shortcut" concept in the Windows sense.
  Unverified here (no macOS runner available to build against locally);
  take it on the same trust level as everything else in this doc that's
  sourced from Tauri's documentation rather than a real local build.

## Running it unsigned

Every secret above is optional. If none are set, the workflow still
builds and attaches installers for all three platforms — just without a
trusted signature. This is enough to validate the pipeline itself (does
the build succeed on all three platforms, do the installers actually
install and launch) before spending money on certificates, but an
unsigned build should not be the one pointed at from a public download
page.

## Verifying what shipped

`tauri-action` silently degrades to an unsigned/ad-hoc build when a
secret is missing rather than failing the job — by design, so the
pipeline stays usable while certificates are still being set up, but it
also means a misconfigured secret (a typo in the name, an expired
certificate) fails the same quiet way. Before publishing a draft,
confirm signing actually happened:

- **Windows**: right-click the `.msi`/`.exe` → Properties → Digital
  Signatures tab should list your certificate, not be absent.
- **macOS**: `codesign -dv --verbose=4 PoolAuPot.app` should show
  `Authority=Developer ID Application: ...`, and
  `spctl -a -vv PoolAuPot.app` should say `accepted` /
  `source=Notarized Developer ID`, not `rejected`.

## Not automated by this pipeline

- **Auto-update.** There is no `updater` plugin configured
  (`src-tauri/tauri.conf.json` has no `plugins.updater` block), so this
  workflow does not generate or sign update manifests/`latest.json` — a
  separate, larger feature (Tauri's updater has its own signing key pair,
  distinct from Authenticode/notarization) that hasn't been decided on
  yet.
- **Version bumping.** `tauri.conf.json`/`package.json` versions are
  bumped by hand before tagging, not derived from the tag or automated
  via a release-please-style bot.
- **Changelog generation.** The release body is a static pointer to
  `docs/roadmap.md` rather than an auto-generated changelog from commit
  history.
