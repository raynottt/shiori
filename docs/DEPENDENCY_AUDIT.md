# SHIORI Dependency Audit

**Status:** Existing dependency inventory unavailable; proposed policy  
**Audit date:** 2026-11-28  
**Related:** [Architecture](ARCHITECTURE.md) · [Performance plan](PERFORMANCE_PLAN.md) · [Roadmap](ROADMAP.md)

## 1. Verified repository state

The GitHub repository was empty at inspection. The contents endpoint reported an empty repository; branch listing was empty; commit/tree inspection returned GitHub's empty-repository response. No Cargo.toml, Cargo.lock, toolchain file, source, build script or dependency graph existed.

This does not mean an existing application has been audited as having zero dependencies. It means no application manifest or dependency declarations were available. Exact versions, maintenance status, MSRV, compile-time impact, binary size and runtime memory cannot be verified.

No dependencies were installed or added during this documentation task.

## 2. Mandatory stack

| Area | Required |
|---|---|
| Language | Stable Rust |
| Desktop | eframe |
| UI | egui through compatible eframe |
| Rendering | Explicit glow; wgpu must not be enabled |
| Database | SQLite |
| Serialization | serde where structured serialization is needed |
| Hashing | BLAKE3 preferred |
| Platform priority | Windows 10/11 x64 |

Select compatible eframe/egui releases and verify the resolved feature graph. Enable native platform features and glow; disable default features where necessary to avoid wgpu or other unwanted backends. Verify the result rather than assuming feature behavior.

## 3. Proposed dependency assessment

These are recommendations, not installed-crate findings.

| Dependency/capability | Purpose | Required? | Runtime implications | Recommendation |
|---|---|---:|---|---|
| eframe | Native lifecycle/window integration | Yes | Native window/rendering costs; measure actual build | Required; explicit glow |
| egui | Immediate-mode UI | Yes | UI state, tessellation and fonts use resources | Use eframe-compatible version |
| glow | OpenGL abstraction/backend | Yes | Driver/texture costs not predictable from crate alone | Select explicitly; no wgpu |
| rusqlite | SQLite Rust binding | Recommended | Page cache/statement memory depends on use | Evaluate bundled SQLite for predictable Windows packaging |
| serde | Typed serialization | Yes where needed | Depends on data volume | Derive only across real serialization boundaries |
| serde_json | Settings/provider JSON | Conditional | JSON tree allocations scale with payload | Use for small settings and bounded provider payloads |
| blake3 | Streaming content hash | Recommended | Fixed-buffer streaming; throughput hardware/build dependent | Incremental hasher, no whole-file read |
| thiserror | Typed error enums | Optional | Expected negligible runtime impact | Useful ergonomics; standard errors also viable |
| crossbeam-channel | Bounded worker channels | Optional | Queue capacity bounds retained messages | Start with std sync_channel |
| image | Preview decoding | Conditional | Decoded pixels may dominate memory | Add only at image stage; disable unused formats and cap dimensions |
| tempfile | Temporary test roots | Test-only | No production runtime cost as dev dependency | Add for filesystem/database integration tests |
| url | URL parsing/validation | Conditional | Small per-URL parsing allocations | Add if robust parsing is needed |
| rfd/native dialog | File/folder selection | Conditional | Platform integration and dependency graph | Evaluate at storage-root selection stage |
| tracing | Structured diagnostics | Optional | Unbounded event volume/logging can cost memory | Consider bounded local diagnostics; no telemetry |
| Archive library | Inspect archive metadata | Not initially | Decompression/indexing can be expensive | Store archives opaquely until a defined feature needs inspection |

No exact RAM cost should be attributed to a crate without a measured build and workload.

## 4. Decisions and alternatives

### SQLite binding

Evaluate rusqlite with bundled SQLite for reproducible Windows distribution. Confirm SQLite version, compile features and licensing/packaging implications.

System SQLite may reduce bundled native code but introduces runtime availability and version variation. For an ordinary Windows desktop release, bundled SQLite is likely more predictable. Do not add a migration framework automatically; ordered SQL migrations plus schema versioning are sufficient initially.

### Channels and workers

Start with std::sync::mpsc::sync_channel and a few owned threads. Use typed command/result enums and cancellation flags. Crossbeam is an alternative if channel selection/ergonomics solve a concrete coordination problem.

Do not introduce Tokio merely to hash files, query SQLite or decode local images. These blocking operations suit bounded native workers. Reassess only if a future provider requires many concurrent network operations.

### Serialization

Use serde for small settings and provider payloads where JSON is appropriate. Relational entities belong in SQLite, not a serialized whole-catalog document. Bound and validate untrusted provider responses.

### Image handling

Do not add an image crate until the thumbnail stage. Select only required formats, enforce decode limits and benchmark worst-case pixel memory.

### Hashing

BLAKE3 supports incremental hashing. Stream files through a fixed buffer. Do not claim throughput before measuring on target Windows hardware.

## 5. Build and feature policy

- Use stable Rust and commit Cargo.lock for the application binary.
- Inspect cargo tree -e features to ensure glow is enabled and wgpu absent.
- Keep test-only crates in dev-dependencies.
- Avoid speculative async runtimes, serialization frameworks, archive libraries and logging stacks.
- Review licenses and transitive dependencies before distribution.
- Consider advisory scanning in CI, while reviewing advisories and upgrade impact rather than treating a tool as a substitute for judgment.

## 6. Required validation once Cargo exists

At Stage 0 record rustc/cargo versions, cargo metadata, cargo tree and cargo tree -e features. Inspect the x86_64-pc-windows-msvc target graph, release binary size and build duration. Review licenses/MSRV of direct and transitive crates. Compile and run the minimal native window on Windows.

Do not infer runtime memory from dependency count or compile-time size.

## 7. Unresolved dependency decisions

- Exact eframe/egui version and glow feature configuration.
- Bundled versus system SQLite.
- Native file dialog crate versus Windows APIs.
- Image decoder and supported formats.
- Whether a dedicated URL parser is needed.
- Whether standard channels remain sufficient after worker coordination exists.

These are deferred to the relevant stage. No dependency has been installed or compile-tested in this empty repository.
