# Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

## Scope

This policy applies to official Windows release binaries of the **Bern** CLI (`bern.exe`) built and published from the public [AimesSoft/Bern](https://github.com/AimesSoft/Bern) repository under the [MIT License](LICENSE):

- `bern-x86_64-pc-windows-msvc.zip` (`bern.exe`)
- `bern-aarch64-pc-windows-msvc.zip` (`bern.exe`)

Only binaries compiled from committed, tagged revisions (`refs/tags/v*`) of this open-source repository are eligible for release signing. Third-party or closed-source binaries are never submitted for signing.

## Build and Signing Process

- **Automated CI builds only**: Release binaries are built exclusively on GitHub-hosted runners (`windows-2025`) by [`.github/workflows/release.yml`](.github/workflows/release.yml). Local developer builds are never signed with release certificates.
- **Verifiable provenance**: Unsigned Windows binaries are uploaded via `actions/upload-artifact@v4` inside the release workflow and submitted to SignPath via `signpath/github-action-submit-signing-request@v3` with the GitHub artifact ID, so SignPath verifies the exact repository, tag, commit, and workflow provenance before signing.
- **HSM-backed keys**: Private signing keys are generated and stored exclusively inside SignPath's Hardware Security Modules (HSMs) and never leave SignPath infrastructure.
- **Signature verification**: After SignPath returns the signed binary, the workflow verifies the Authenticode signature (`Get-AuthenticodeSignature`) before archiving and publishing the GitHub Release.

## Roles and Security

- **Committers and Reviewers**: Project maintainers with push access to `AimesSoft/Bern`.
- **Approvers**: Designated repository maintainers responsible for approving release signing requests in SignPath.
- **Authentication**: Multi-factor authentication (MFA) is required for all maintainer accounts on GitHub and SignPath.

## Privacy Policy

The Bern CLI (`bern.exe`) runs locally as a compiler, code generator, and build/packaging driver. It does not collect telemetry, analytics, crash reports, or personal user data, and makes network requests only when explicitly triggered by the user's build or dependency steps (such as fetching public NuGet/Cargo packages required to build a user's project).

## Reporting Security Issues

If you believe a signed Bern binary has been compromised or misused, please open a private security advisory on GitHub at [AimesSoft/Bern/security/advisories](https://github.com/AimesSoft/Bern/security/advisories).
