# Security Policy

## Supported versions

Security fixes are prioritized for the latest supported SHIORI release and the active development branch. Development builds may contain incomplete functionality and should not be treated as production-ready releases.

## Reporting a vulnerability

Please do not publish exploitable vulnerability details in a public issue.

Use GitHub Private Vulnerability Reporting when enabled for this repository. If private reporting is unavailable, contact the maintainer through https://github.com/raynottt.

Include a description, affected functionality and versions, reproduction steps, potential impact, a proof of concept or relevant logs with private information removed, and a suggested mitigation if available.

## Security-sensitive areas

- Filesystem path validation and traversal prevention.
- Symlink and Windows reparse-point handling.
- Import staging and interrupted-operation recovery.
- Archive and image processing limits.
- SQLite integrity and migrations.
- Storage relocation.
- Asset deletion and reference validation.
- Untrusted external metadata.
- Optional provider credentials.
- Direct and transitive dependency vulnerabilities.

## User data

SHIORI is designed to keep local files local. Local archives and private collection data must not be silently uploaded to external services.

Operations affecting user files must be explicit and recoverable wherever practical.

## Coordinated disclosure

Please allow the maintainer reasonable time to investigate and address a reported vulnerability before public disclosure. The maintainer will coordinate a fix and public advisory where appropriate.

## Scope

Reports concerning the SHIORI application, its official repository, and maintained release artifacts are in scope. Vulnerabilities in unrelated upstream dependencies should normally be reported to their respective maintainers; reference upstream advisories in SHIORI issues when relevant.
