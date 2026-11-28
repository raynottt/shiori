<div align="center">

<img src="docs/badges/shiori.svg" alt="SHIORI — A quiet archive for game modifications" />

### A quiet place for your game modifications.

**Organize. Collect. Preserve.**

[English](README.md) · [Русский](README.ru.md)

<img src="docs/badges/rust.svg" alt="Rust" />
<img src="docs/badges/native.svg" alt="Native desktop" />
<img src="docs/badges/glow.svg" alt="Glow renderer" />
<img src="docs/badges/sqlite.svg" alt="SQLite catalog" />

<img src="docs/badges/local.svg" alt="Local first" />
<img src="docs/badges/windows.svg" alt="Windows 10 and 11" />
<img src="docs/badges/memory.svg" alt="Memory target" />
<img src="docs/badges/mit.svg" alt="MIT License" />
<img src="docs/badges/development.svg" alt="In development" />

**Japanese Archive · Native Rust · Local-first**

*Keep your mods. Preserve your builds. Own your archive.*

</div>

---

> **Project status:** SHIORI is actively developed. This README describes the intended complete product experience; actual feature availability depends on implementation and release milestones.

## Vision

SHIORI is a native desktop archive for video game modifications. It is made for players who maintain multiple games, collect modifications from different sources, experiment with different builds, and want their libraries to stay organized.

Mods often end up scattered across Downloads folders, browser bookmarks, external drives, temporary directories, and old game installations. SHIORI brings that material together in one structured personal archive.

**Your game modifications deserve a proper home.**

The product takes inspiration from the idea of an archive: not simply downloading something, but keeping it catalogued, traceable, reusable, and safe. Its visual emblem is the Japanese character **蔵**, used as a restrained archival seal.

## What is SHIORI?

SHIORI is a personal mod library and collection manager. Each game has its own profile; each profile can contain multiple collections; every mod can be catalogued with its source, description, tags, metadata, and local files.

SHIORI is not intended to replace Vortex, Mod Organizer 2, or other mod deployment tools. Its purpose is different:

**Cataloguing, organizing, storing, and preserving mod collections.**

The library is local-first. The user controls the catalog database and physical storage locations. Core library workflows do not depend on a cloud account.

## The SHIORI experience

1. Add a game to the library.
2. Create collections for different play styles, visual setups, or experiments.
3. Add mods by importing local files or saving original source links.
4. Organize entries with descriptions, authors, versions, tags, and metadata.
5. Reuse the same stored file across multiple collections without duplicating its contents.
6. Open the original mod page or reveal the local asset in the filesystem whenever needed.

A single library can contain many games and thousands of catalogue entries while remaining compact, searchable, and responsive.

## Games and collections

A game profile is the top-level organizational unit. Users can create as many profiles as they need; SHIORI does not depend on a hardcoded game list.

Example:

    SHIORI
    ├── Red Dead Redemption 2
    │   ├── Vanilla Plus
    │   ├── Realism
    │   └── Graphics Overhaul
    ├── Minecraft
    │   ├── Survival
    │   ├── Performance
    │   └── Visual Enhancements
    ├── Grand Theft Auto V
    │   ├── Single Player
    │   └── Visual Modifications
    └── Ready or Not
        ├── Tactical
        └── Gameplay

Collections are organizational profiles, not separate game installations. A mod may belong to multiple collections of the same game.

## Mod catalog

A mod is a catalogue entry, not merely a file path. A record can contain:

- Name and description.
- Author and version.
- Game association and collection membership.
- Tags and user notes.
- Original source URL and provider.
- Provider-specific metadata and identifiers.
- Preview image.
- One or more local asset references.
- Original filenames and file details.

A mod may be catalogued before its files are downloaded or imported. Source references and local assets are independent, so the catalogue can preserve information about mods that are temporarily unavailable.

Manually curated metadata remains under the user's control. External refreshes must not silently overwrite user-authored fields.

## Local asset archive

SHIORI stores imported mod files as ordinary filesystem objects in a user-selected storage location. SQLite stores metadata and relationships, not large mod archives as database BLOBs.

The asset system is designed around content identity rather than collection-specific copies:

- Streaming BLAKE3 hashing.
- Duplicate detection.
- One canonical physical object per content hash within a storage root.
- Reusable assets referenced by multiple mods and collections.
- Stable content-addressed paths.
- Import staging and recoverable finalization.
- Interrupted-operation recovery.
- File verification and missing-asset reporting.
- Explicit, reference-checked deletion.
- Verified storage relocation.

The same file can be reused by several mod entries without being copied into each collection.

## Sources and metadata

A mod can retain its original source page independently of local file availability. SHIORI can open source pages in the default browser and, where supported, retrieve title, author, version, short description, preview image, and provider-specific identifiers.

External metadata is optional. Integrations must use supported APIs, respect provider terms, authentication requirements, and rate limits, and fail without damaging local data. The core library remains useful offline.

## Search and organization

The catalogue is designed for large libraries. Search, filtering, and sorting can work across game, collection, mod name and description, author, version, tags, source provider, and local asset availability.

Large result sets use database pagination and visible-row virtualization rather than loading the entire library into memory.

## Interface and visual identity

### Japanese Archive / Industrial Minimalism

SHIORI combines a restrained Japanese archival aesthetic with modern industrial interface design. The intended interface is quiet, precise, compact, professional, and information-dense.

Japanese inspiration comes from composition, typography, geometry, material tones, and subtle archival details—not decorative stereotypes.

### Layout

- **Left sidebar:** Library, Games, Collections, Storage.
- **Central workspace:** game profiles, collection views, searchable mod lists, compact metadata rows, filters, and sorting.
- **Right inspector:** selected mod description, source, local files, tags, metadata, collection membership, and contextual actions.
- **Top toolbar:** search, filters, sorting, and context-sensitive actions.

The interface prioritizes information density and fast navigation over oversized cards, excessive whitespace, or decorative effects.

### Core palette

| Token | Hex | Purpose |
|---|---|---|
| Ink | #111416 | Main background |
| Iron | #202528 | Panels and primary surfaces |
| Ash | #353B3C | Borders and secondary surfaces |
| Vermilion | #B84636 | Restrained accent |
| Washi | #D6CCB9 | Primary text and highlights |

### Six official themes

1. **Japanese Archive** — ink, graphite, ash, muted vermilion, and warm washi.
2. **Ink Mono** — monochromatic graphite and neutral contrast.
3. **Warm Washi** — warm paper-inspired light surfaces and charcoal typography.
4. **Iron Forge** — industrial graphite and muted copper.
5. **Midnight Indigo** — deep navy and subdued indigo.
6. **Moss Archive** — dark green archival tones and earthy neutrals.

All themes share the same semantic token model, interaction states, and geometry scale. Changing a theme must not reload library data or reinitialize the renderer.

See [Branding and Visual Design](docs/BRANDING.md).

## Architecture

SHIORI is a native Rust desktop application built as a modular monolith.

| Layer | Technology | Responsibility |
|---|---|---|
| Language | Rust | Application and domain logic |
| Desktop framework | eframe | Native window and lifecycle |
| UI | egui | Immediate-mode desktop interface |
| Renderer | glow | OpenGL backend |
| Catalog database | SQLite | Metadata, settings, and relationships |
| Serialization | serde | Structured settings and provider data |
| Content hashing | BLAKE3 | Streaming asset identity |
| Primary platform | Windows 10 / 11 x64 | Main desktop target |

Core boundaries remain explicit: domain rules do not depend on egui; UI rendering does not execute SQL; slow filesystem and network operations do not run on the UI thread; physical assets are separate from catalogue metadata; worker queues and caches are bounded; images are decoded lazily; external metadata is optional.

The native application does not use Electron, Tauri, WebView, React, or a JavaScript application runtime.

See [Architecture](docs/ARCHITECTURE.md).

## Performance

Performance is a core product requirement, not a late optimization task.

| Scenario | Memory target |
|---|---:|
| Idle after startup | ≤ 65 MiB |
| Typical use | ≤ 90 MiB |
| Several active collections | ≤ 120 MiB |

These are engineering acceptance targets, not universal guarantees or claims about every machine. Measurements must use release builds and identify the metric, operating system, dataset, and test conditions.

The design emphasizes lazy loading, paginated database reads, virtualized lists, streaming file operations, fixed-size buffers, bounded background workers and caches, no unnecessary idle polling, and no expensive filesystem/database/network work in the UI frame loop.

The primary physical-memory acceptance metric is Windows private working set. Total working set and private committed bytes are reported separately.

See [Performance Plan](docs/PERFORMANCE_PLAN.md).

## Privacy and ownership

SHIORI is designed around local ownership: no mandatory account, subscription, cloud storage, automatic upload of local mod archives, or hidden telemetry. The user selects local asset storage. Existing catalog data remains available offline. Optional external providers can be disconnected.

See [Privacy Principles](docs/PRIVACY.md).

## Data safety

Mod archives and collections may represent significant time and effort. File operations must be explicit, inspectable, and recoverable wherever practical.

- Imports use staging and verification.
- Interrupted operations can be reconciled.
- Managed paths are validated.
- Duplicate content is reused.
- Removing a collection or mod does not implicitly delete physical files.
- Asset deletion checks every live reference and requires explicit intent.
- Unknown files are never silently deleted.

See [Data Safety](docs/DATA_SAFETY.md).

## Build from source

Requirements: Rust stable, Git, and native build prerequisites for the selected target. Windows 10/11 x64 is the primary platform. Install Rust with [rustup](https://rustup.rs/).

    git clone https://github.com/raynottt/shiori.git
    cd shiori
    cargo fmt --all -- --check
    cargo check
    cargo test
    cargo build --release
    cargo run --release

Cargo generates Cargo.lock during dependency resolution when it is absent. Commit the generated lockfile. Once present, use --locked for reproducible checks and builds.

Inspect the resolved backend:

    cargo tree -e features

Confirm that glow is selected and wgpu/egui-wgpu are not included unintentionally. The manifest alone is not a substitute for checking the resolved feature graph.

## Documentation

| Document | Description |
|---|---|
| [Architecture](docs/ARCHITECTURE.md) | Application boundaries, lifecycle, and technical decisions |
| [Database schema](docs/DATABASE_SCHEMA.md) | SQLite entities, constraints, and migrations |
| [Storage design](docs/STORAGE_DESIGN.md) | Content-addressed files, import, recovery, and deletion |
| [Performance plan](docs/PERFORMANCE_PLAN.md) | Memory budgets, benchmarks, and profiling |
| [Dependency audit](docs/DEPENDENCY_AUDIT.md) | Dependency policy and licensing review |
| [Roadmap](docs/ROADMAP.md) | Staged product and engineering plan |
| [Branding](docs/BRANDING.md) | Visual identity, themes, tokens, and geometry |
| [Privacy](docs/PRIVACY.md) | Local-first and network principles |
| [Data safety](docs/DATA_SAFETY.md) | File integrity, recovery, and destructive-operation policy |

## Contributing and security

Bug reports, reproducible investigations, documentation improvements, tests, and focused pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), and [SECURITY.md](SECURITY.md). Security issues should be reported privately where possible.

## AI-assisted development

AI tools may assist with architecture, implementation, refactoring, testing, and documentation. Generated output is not automatically correct, secure, or performant. Changes remain subject to review and validation. See [AI_DISCLOSURE.md](AI_DISCLOSURE.md).

## License

SHIORI's original source code and project-authored documentation are distributed under the **MIT License**. See [LICENSE](LICENSE). External software dependencies retain their own licenses; the SHIORI MIT License does not relicense upstream libraries.

<div align="center">

<img src="docs/badges/shiori.svg" alt="SHIORI" />

**蔵 — Preserve your collection.**

*Organize with intention. Keep what matters.*

</div>
