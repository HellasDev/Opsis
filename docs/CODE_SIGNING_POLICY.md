# Code signing policy

## Current status

The v0.1.0 and v0.1.1 Windows artifacts were published unsigned while the project was
being established. Opsis is preparing a future application to SignPath
Foundation for free open-source signing. Until an application is accepted and a
signed release is published, users should expect the standard SmartScreen
warning for a new unsigned publisher.

## Policy after admission

Free code signing provided by SignPath.io, certificate by SignPath Foundation.

SignPath will sign only artifacts built by the Opsis GitHub Actions pipeline
from this public repository. Every signing request requires manual approval by
the approver. Build scripts, workflow files and dependency lock changes are
reviewed before release.

## Roles and members

- Committers and reviewers: [George Bereveskos (@HellasDev)](https://github.com/HellasDev)
- Approvers for signing requests: [George Bereveskos (@HellasDev)](https://github.com/HellasDev)
- Source repository owner: [@HellasDev](https://github.com/HellasDev)

Opsis is currently a single-maintainer project. Changes from non-committers are
reviewed through pull requests. Access to GitHub and signing services must use
multi-factor authentication.

## Artifact and provenance rules

- Sign only original Opsis binaries produced from this repository; never sign
  third-party binaries or local developer machines.
- Build from reviewed `main` or release-tag commits in GitHub Actions with a
  locked Cargo dependency graph.
- Windows binaries carry `ProductName=Opsis`, a matching product/file version
  and the project identity through the build's Windows resource metadata.
- Sign the final executable after the build and verify the Authenticode
  signature before packaging or publishing assets.
- Publish the source commit, release assets and SHA-256 manifest together.
- SignPath origin verification restrictions should require the trusted build
  system and the allowed release branch/tag policy.

## Privacy

Opsis does not transmit inspected host data or telemetry. The full policy is in
[PRIVACY.md](../PRIVACY.md).
