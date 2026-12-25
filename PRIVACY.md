# Privacy policy

Opsis is a local terminal application. It has no account system, telemetry,
analytics, advertising, crash upload, update service, listening socket or
Opsis-operated network service.

This program will not transfer any information to other networked systems
unless specifically requested by the user or the person installing or operating
it.

Opsis inspects the visible host through local OS APIs and trusted native
executables. Process command lines, service information and log records may be
sensitive; they are processed in memory for display and are not persisted or
transmitted by Opsis. The optional configuration file stores display and refresh
preferences only. It does not collect credentials or upload inspected content.

Windows v0.1.0 and v0.1.1 artifacts have not yet been code-signed. When signing is enabled,
the signing provider receives the release artifact and provenance metadata
needed to sign it; inspected host data is never part of a signing request.

Third-party dependencies and native OS commands remain subject to their own
licenses and privacy terms. The app does not invoke a remote service on the
user's behalf.
