# Security policy

## Supported versions

Security fixes are provided for the latest v0.1.x release and the current
`main` branch. Older release artifacts are unsupported once a fixed release is
available.

## Reporting a vulnerability

Report vulnerabilities privately through
[GitHub Security Advisories](https://github.com/HellasDev/Opsis/security/advisories/new).
Do not include exploit details, credentials, private logs, or host information
in a public issue or discussion.

Include the affected version and operating system, the impact, minimal
reproduction steps, and any mitigation you have identified. The maintainer will
validate the report and coordinate a fix and disclosure through the private
advisory.

## Security-sensitive areas

- Process and service target validation, self-termination refusal, and action
  confirmation.
- Native command execution without shell interpolation.
- Removal of terminal escape sequences, control characters, and bidirectional
  text overrides before display.
- Bounds and timeouts for native commands, log cursors, and output capture.
- Release build integrity and future code-signing provenance.

A SmartScreen warning caused only by an unsigned release or a new file hash with
no reputation is a trust and distribution issue, not a software vulnerability.
See the [code signing policy](docs/CODE_SIGNING_POLICY.md).
