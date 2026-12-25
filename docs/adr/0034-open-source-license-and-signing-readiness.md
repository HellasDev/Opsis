# ADR 0034: Open-source license and signing readiness

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Opsis is a public standalone repository with released binaries. The first release
had no project license or community policy files. A SignPath Foundation
application needs an OSI-approved license, public maintenance and release
history, documentation, a privacy policy, a code-signing policy, and clear roles.

The project is maintained by an individual in Greece without a registered
company. Azure Artifact Signing Public Trust does not accept individual
developers outside the USA and Canada. A commercial certificate requires annual
cost and identity validation. SignPath Foundation is the intended future route;
this decision does not enable signing.

## Decision

Opsis is dual licensed under **MIT OR Apache-2.0**, at the user's option. These
are two permissive OSI-approved licenses, not a free/commercial split. Copyright
is held by George Bereveskos. Contributions intentionally submitted are accepted
under the same terms unless stated otherwise. The contributor process asks for
Developer Certificate of Origin sign-off.

The repository includes the complete license texts, contribution and conduct
guidance, private security reporting, privacy statement, code-signing policy,
issue and pull-request templates, Dependabot configuration, CODEOWNERS, and a
changelog. The README states the current signing status.

`docs/CODE_SIGNING_POLICY.md` records roles, provenance restrictions, and the
fact that current artifacts are unsigned. The project may apply after building
more public maintenance and release history.

Windows builds use `build.rs` to embed ProductName Opsis, matching product and
file versions, description, original filename, company and publisher George
Bereveskos, and copyright. This prepares artifacts for signing policy without
creating or storing a key.

## Consequences

- Users receive patent protection through Apache-2.0 or may choose the simpler
  MIT terms.
- The repository has the public policies and roles needed for a future SignPath
  application.
- Unsigned releases can still show normal SmartScreen reputation warnings.
- No certificate, signing key, credential, or signing workflow exists yet. An
  accepted application would require a separately reviewed workflow and manual
  approval gate.
- CI, build-script, manifest, and lockfile changes receive ownership review
  because they affect artifact provenance.
