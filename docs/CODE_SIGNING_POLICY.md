# Code signing policy

## Current status

All Windows artifacts published through v0.1.2 are unsigned. Opsis is preparing
an application to SignPath Foundation for free open-source signing. Until that
application is accepted and a signed release is published, Windows may show the
standard SmartScreen warning for a new unsigned publisher.

## Policy after admission

Free code signing provided by SignPath.io, certificate by SignPath Foundation.

SignPath will sign only artifacts built by Opsis from this public repository in
GitHub Actions. Every signing request requires manual approval. Changes to build
scripts, workflows, and dependency locks receive review before release.

## Roles and members

- Committer and reviewer: [George Bereveskos (@HellasDev)](https://github.com/HellasDev)
- Approver for signing requests: [George Bereveskos (@HellasDev)](https://github.com/HellasDev)
- Source repository owner: [@HellasDev](https://github.com/HellasDev)

Opsis currently has one maintainer. Changes from other contributors are reviewed
through pull requests. Access to GitHub and signing services must use
multi-factor authentication.

## Artifact and provenance rules

- Sign only original Opsis binaries built from this repository. Do not sign
  third-party binaries or locally built developer executables.
- Build from reviewed `main` or release-tag commits in GitHub Actions with a
  locked Cargo dependency graph.
- Windows binaries carry `ProductName=Opsis`, a matching product and file
  version, and the project identity in their Windows resource metadata.
- Sign the final executable, verify its Authenticode signature, and then package
  or publish it.
- Publish the source commit, release assets, and SHA-256 manifest together.
- Configure SignPath origin verification to accept only the trusted build system
  and the allowed release branch or tag policy.

## Privacy

Opsis does not transmit inspected host data or telemetry. See [PRIVACY.md](../PRIVACY.md).
