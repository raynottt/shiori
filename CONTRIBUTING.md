# Contributing to SHIORI

Thank you for your interest in SHIORI.

SHIORI is an open-source Rust desktop application for organizing, cataloguing, and preserving video game modifications. Contributions are welcome: bug reports, technical discussions, documentation, tests, performance investigations, and focused implementation work.

## Before contributing

Read [README](README.md), [Architecture](docs/ARCHITECTURE.md), [Roadmap](docs/ROADMAP.md), [Branding](docs/BRANDING.md), [Performance plan](docs/PERFORMANCE_PLAN.md), and [Data safety](docs/DATA_SAFETY.md).

For substantial changes, open an issue or discussion first so the scope and architectural impact can be considered.

## Engineering priorities

1. Data integrity and user safety.
2. Memory and CPU efficiency.
3. Reliability and predictable behavior.
4. Maintainable Rust architecture.
5. UI responsiveness.
6. Visual consistency.
7. Additional functionality.

## Technology direction

The application is built around Rust, eframe, egui, and the glow renderer. SQLite is the catalog database; physical assets remain ordinary files in local storage.

Do not introduce a WebView application framework, replace the renderer, or add a major infrastructure dependency without an explicit architectural reason.

## Code quality

- Keep changes focused and cohesive.
- Prefer simple, explicit Rust.
- Avoid unnecessary dependencies, abstractions, and unsafe code.
- Handle errors explicitly.
- Keep slow filesystem, database, image, and network operations off the UI thread.
- Keep background queues and caches bounded.
- Add tests for important domain, database, and storage behavior.

Format code with `cargo fmt --all`. Validate using `cargo check` and `cargo test`. Build optimized releases with `cargo build --release`.

Report only commands that were actually executed, including relevant failures.

## Performance-sensitive changes

When a change affects rendering, memory, storage, image processing, or background execution:

- Explain expected resource implications.
- Avoid unbounded memory growth.
- Avoid unnecessary cloning and per-frame allocation.
- Stream large file operations.
- Avoid blocking the UI thread.
- Include reproducible measurements when claiming an improvement.
- Distinguish measurements from estimates.

## Data safety

Never introduce silent destructive file operations. Any operation that removes, replaces, relocates, or overwrites user files must include safeguards, explicit user intent, and failure-path tests.

## Dependencies

Every new dependency needs a concrete purpose, an assigned responsibility, maintenance and licensing review, and an explanation of runtime and build implications. Do not add dependencies merely because they are popular.

Update the dependency audit and third-party notices when the resolved dependency inventory changes.

## Documentation

Update documentation when an architectural or product decision changes. Keep product intent separate from implementation status. Do not describe planned functionality as shipped.

## Pull requests

A pull request should explain the problem, motivation, implementation, architectural reasoning, relevant tests and validation, performance implications, data migration or compatibility concerns, and any new dependencies.

Keep each pull request focused on one coherent result. Include screenshots for meaningful UI changes.

## License

By submitting a contribution, you agree that your original contribution may be distributed under the project's MIT License, unless otherwise agreed in writing.
