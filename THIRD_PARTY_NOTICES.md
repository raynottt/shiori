# Third-Party Software Notices

SHIORI is an original desktop application developed in Rust. Its product identity, application logic, interface design, architecture, and project-authored documentation are maintained as original SHIORI work.

The application uses independently developed open-source software libraries for desktop infrastructure and may use additional libraries as functionality is implemented.

## Current desktop foundation

| Software | Role | Dependency relationship |
|---|---|---|
| eframe | Native desktop application framework | Direct Cargo dependency |
| egui | Immediate-mode UI | Integrated through eframe |
| glow | OpenGL rendering backend | Selected through eframe features |

Exact versions and license identifiers are defined by the resolved Cargo dependency graph and Cargo.lock.

## Planned infrastructure

The product architecture specifies SQLite for catalog persistence, serde where structured serialization is needed, and BLAKE3 for streaming content hashing. Additional libraries may be introduced only when justified by an implementation requirement.

This section is not a declaration that every planned technology is already a direct Cargo dependency.

## Licensing

SHIORI's MIT License applies to original SHIORI code and project-authored materials. It does not replace, override, or relicense any upstream dependency. Each dependency retains its original copyright and license terms. Required notices must be preserved when distributing the application.

## Original project assets

The SHIORI emblem, original project SVG badges, visual identity, and project-authored documentation are maintained as SHIORI materials.

No third-party artwork, font, audio, or external media asset is implied to be bundled with the project. Any future external asset must be reviewed for provenance and redistribution rights before inclusion.

## Release verification

Before publishing a release, inspect Cargo.lock, generate a complete direct and transitive dependency inventory, verify license identifiers and required notices, review bundled native libraries, review fonts and media separately, and update this document.

Do not infer the license of an upstream dependency from SHIORI's MIT License.
