# Security policy

## Supported versions

Security fixes are provided for the latest v0.1.x release and the current
`main` branch. Older release artifacts are not supported after a fixed release
is available.

## Reporting a vulnerability

Do not open a public issue for a vulnerability or include exploit details,
credentials, private logs or personal host information in a public discussion.

Report privately through GitHub Security Advisories:

<https://github.com/HellasDev/Opsis/security/advisories/new>

Include the affected version and OS, impact, minimal reproduction steps and any
mitigation you have identified. The maintainer will coordinate validation and a
fix through the private advisory before public disclosure.

## Security-sensitive areas

- process identity validation, self-termination refusal and confirmation flow;
- service target/scope validation and action confirmation;
- command execution without shell interpolation;
- terminal escape, control-sequence and bidirectional-text sanitization;
- log cursor, output-size and timeout boundaries;
- release build integrity and future code-signing provenance.

SmartScreen warnings caused solely by an unsigned release or a new file hash
without established reputation are release/trust concerns rather than a
software vulnerability. See the [code signing policy](docs/CODE_SIGNING_POLICY.md).
