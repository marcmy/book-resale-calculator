# Rust migration audit

The native rewrite is a Windows x64 MSVC executable; the browser calculator remains supported. No marketplace credentials or background updater installation are required.

## Verification and release checklist

- Locked Rust dependencies; Cargo and Actions Dependabot schedules and groups.
- Stable Rust formatting, Clippy, unit tests, browser/native parity tests, and native GUI smoke test.
- Minimum Rust 1.88.0 compilation check.
- PE import check (no Visual C++ Redistributable), x64 GUI subsystem, ASLR, DEP and high-entropy ASLR.
- Release artifacts must contain the expected executable and matching SHA-256 checksum.
- RustSec audit, Trivy, Syft SBOM/dependency snapshot and zizmor; private vulnerability reporting and secret scanning/push protection enabled.
- Check official USPS Notice 123 daily, validate the entire table before committing, and dispatch the release workflow after a changed rate table. Native clients refresh independently.

## After the Rust branch is merged

1. Confirm the CodeQL default setup adds Rust to its existing Actions and JavaScript coverage and that an actual Rust analysis succeeds. Before the merge, the default branch contains no Rust; the existing green CodeQL checks therefore do not prove native source coverage. Keep default setup enabled rather than adding a conflicting advanced workflow.
2. Confirm the published alpha.2 EXE and checksum; the existing Scoop manifest can discover it because its versioned asset naming convention has not changed. Verify the bucket's generated hash against the released asset.
3. Confirm the first scheduled changed-rate update and corresponding release dispatch when USPS publishes new rates. The live scraper and feed probe were tested, but a changed-rate workflow publication has not been exercised on main.

## Explicitly retained behavior and limitations

- Existing rolling releases replace assets under a versioned tag. This is not an immutable release policy: a later build at the same version can invalidate Scoop's recorded hash. Prefer unique immutable versions for future releases; this audit does not silently change the established release numbering or publish a new tag.
- Existing Media Mail calculation behavior clamps weights above 70 pounds to the 70-pound price and treats nonpositive weights as zero shipping. That is inherited behavior, not a USPS eligibility check. Do not use those outputs to quote an ineligible package; changing them requires a deliberate calculator behavior/UI decision.
- The source repository has no explicit license. Cargo publication is disabled; do not infer a new open-source license from the Rust migration.
- Actual cross-machine UI accessibility, dropdown interaction, Windows DPI variation, clean-OS execution and SmartScreen reputation are not guaranteed by unit tests or PE imports.
- The application is unsigned. Authenticode signing is optional future distribution work; no signing certificate or credentials are present.
- The existing JavaScript updater remains a build-time maintenance tool, not a desktop runtime dependency.
