# ADR 0034 — Open-source license and SignPath Foundation readiness

- **Status:** accepted
- **Date:** 2026-12-25
- **Related:** ADR 0033

## Context

Opsis is now a public standalone repository with released binaries, but the initial release was published without a project license or community governance files. That prevents the source from being open source and makes the project ineligible for free SignPath Foundation signing. SignPath Foundation requires an OSI-approved license without commercial dual-licensing for every component, no proprietary code, active maintenance, an existing release, public documentation, a code-signing policy, privacy policy and clear contributor/reviewer/approver roles.

The project owner is an individual hobby developer in Greece without a registered company. Azure Artifact Signing Public Trust does not accept individual developers outside the USA and Canada, while a conventional OV certificate costs money annually and requires identity validation. SignPath Foundation is therefore the intended future signing route; signing is not enabled by this decision.

## Decision

Opsis is dual licensed under **MIT OR Apache-2.0**. Both alternatives are OSI-approved permissive licenses; this is not commercial dual-licensing. Copyright is held by George Bereveskos. Users may choose either license. Contributions intentionally submitted for inclusion are dual licensed under the same terms unless explicitly stated otherwise, with Developer Certificate of Origin sign-off encouraged in the contribution process.

The repository provides `LICENSE-MIT`, the complete Apache License 2.0 text in `LICENSE-APACHE`, contribution and Code of Conduct guidance, private security reporting, a privacy statement, issue and pull-request templates, Dependabot maintenance, CODEOWNERS and a changelog. The README states the current signing status and links the project policies.

`docs/CODE_SIGNING_POLICY.md` records the intended SignPath policy, roles, privacy statement and provenance restrictions. It states explicitly that v0.1.0 artifacts are unsigned and that no SignPath certificate is claimed until a signed release exists. The project will apply later after building sufficient public maintenance and release history.

Windows builds embed product metadata through `build.rs`: ProductName Opsis, matching file/product version, the project description, original filename, company/publisher George Bereveskos and copyright. This prepares final artifacts for future SignPath file-metadata restrictions without creating or storing a signing key.

## Consequences

- Every source file and dependency included by the project is distributed under open-source terms; users gain patent protection through Apache-2.0 or can choose the simpler MIT terms.
- The project has the public policies, roles and release provenance needed to apply to SignPath Foundation later.
- Current unsigned Windows artifacts continue to show normal SmartScreen reputation warnings; this ADR does not claim removal of those warnings.
- No certificate, private key, signing credential or SignPath automation is added now. A future accepted application will add a separately reviewed signing workflow and manual approval gate.
- Changes to build scripts, workflows, Cargo manifests and lockfile receive CODEOWNER review because they affect artifact provenance.
