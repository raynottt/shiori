# SHIORI Performance Plan

**Status:** Targets and test protocol; no measurements exist  
**Related:** [Architecture](ARCHITECTURE.md) · [Storage](STORAGE_DESIGN.md) · [Roadmap](ROADMAP.md)

## 1. Objectives

These are acceptance goals, not measured results or guarantees.

| Scenario | Target |
|---|---:|
| Idle after startup | ≤65 MiB |
| Typical use | ≤90 MiB |
| Several active collections | ≤120 MiB |

Use Windows private working set as the primary physical-memory acceptance metric. Also record total working set and private committed bytes separately. Never compare them as if they measured the same resource.

Record machine, OS build, executable version, display scale, window size, dataset, storage device and power profile for every run.

## 2. Resource model

Footprint includes native windowing, eframe/egui, glow driver interactions, SQLite page cache, Rust allocations, worker stacks/buffers, decoded image data and app state. GPU texture memory may not be represented by process private working set; measure it separately where possible.

Rust does not guarantee a small runtime footprint. Allocator retention, graphics drivers, SQLite settings, font atlases and caches must be measured.

## 3. Startup and idle behavior

Startup must not load every game, collection, mod or metadata record; read/hash all stored files; decode all artwork; scan the whole asset root; start provider/network work; or create polling timers.

Load settings, validate/migrate the database, start only required bounded workers and fetch a small first page of summaries. A missing asset root must not prevent opening the catalog.

At idle, workers block on channels. UI repaint is event-driven except genuine animation/progress. No recurring filesystem or metadata refresh is required.

## 4. UI and database

- Never execute SQL inside per-frame widget rendering.
- Query when navigation, filter, sort or search state changes.
- Return compact list projections.
- Fetch details when a mod is selected.
- Use stable keyset pagination; initial page size candidate: 50.
- Virtualize visible rows.
- Avoid repeated temporary string/collection construction in rendering.
- Keep selection as IDs rather than cloned aggregates.
- Coalesce progress and repaint notifications.

Use EXPLAIN QUERY PLAN with realistic fixtures. Add indexes only when query plans and measured latency justify them.

## 5. Images and textures

Image work is lazy and separate from rendering:

1. Request only for visible rows or selected inspector.
2. Check encoded size/dimensions before full decode where supported.
3. Enforce maximum dimensions, decoded pixel count and memory budget.
4. Generate bounded thumbnails; do not retain full-resolution pixels for list views.
5. Persist regenerable thumbnails in a versioned cache.
6. Upload textures only while visible/selected.
7. Track texture entries and estimated GPU bytes.
8. Evict least-recently-used unpinned entries under a strict byte budget.
9. Drop texture handles when no longer needed.

Choose and test decoder limits during implementation. Malformed or decompression-bomb-like images must fail without blocking UI. CPU decoded memory and GPU texture memory are separate accounting domains.

## 6. Bounded background work

Initial design values:

| Worker | Threads | Queue capacity |
|---|---:|---:|
| SQLite | 1 | 64 |
| File import/hash/verify | 1 | 8 |
| Image decode/thumbnail | 1 | 16 |
| Optional metadata | 0 until needed; then 1 | 8 |

These are starting limits, not measured optima. Use bounded channels/back-pressure. Do not spawn one thread per task or introduce Tokio without a concrete concurrency requirement.

Use fixed-size streaming buffers. Check cancellation at safe boundaries. Worker results carry compact IDs/status/progress, not full file buffers or decoded images unless ownership is transferred to a bounded consumer.

## 7. Windows measurement protocol

Measure a Windows 10/11 x64 release build.

Suggested tools:
- Performance Monitor: Process Working Set, Working Set - Private, Private Bytes and CPU counters.
- Process Explorer for live inspection.
- Windows Performance Recorder/Analyzer for deeper startup, CPU and memory investigation.
- GetProcessMemoryInfo with PROCESS_MEMORY_COUNTERS_EX for programmatic sampling.

| Metric | Meaning |
|---|---|
| Working set | Resident process pages, including shareable pages |
| Private working set | Resident pages private to process |
| Private bytes / PrivateUsage | Private committed virtual memory; not physical RAM |
| Peak working set | Maximum resident working set observed since start |
| Process CPU | CPU used over a specified interval |

Compare the memory budget against private working set. Report private bytes and total working set separately. Do not label private bytes as RAM usage.

## 8. Reproducible scenario

Keep hardware, Windows build, power profile, window dimensions, release build, dataset and storage medium constant.

1. Launch; record cold-start duration.
2. Repeat; record warm-start duration.
3. Wait for migrations and initial queries to finish.
4. Leave idle for five minutes.
5. Sample memory and CPU at a fixed interval (for example, one second).
6. Open four game profiles and several collections.
7. Browse approximately 5,000 mod records through paginated views.
8. Search, filter and sort representative lists.
9. Open/close the inspector repeatedly.
10. Request thumbnails and scroll image-bearing entries.
11. Return to idle and measure memory recovery.
12. Close and verify orderly worker shutdown.

Perform at least five runs where practical. Report median and worst observed values; separate cold and warm startup.

## 9. Benchmark fixture

Use synthetic metadata and generated or legally redistributable files.

| Entity | Count |
|---|---:|
| Games | 4 |
| Collections | 24 |
| Mods | 5,000 |
| Collection memberships | 15,000 |
| Stored assets | 8,000 |
| Mod-to-asset links | 12,000 |
| Tags | 500 |
| Mod-to-tag links | 20,000 |
| Images | 400 |

Mix small, large, duplicate and unique files. Use a separate multi-gigabyte streaming hash test; interactive fixture must not require huge downloads.

## 10. Additional performance tests

- BLAKE3 throughput and peak memory at multiple file sizes.
- Unique and duplicate import throughput.
- Queue saturation and back-pressure.
- SQLite page/list query latency at 5,000+ mods.
- Search/filter/sort response time.
- Thumbnail latency and peak decode memory.
- Texture cache occupancy/eviction.
- Five-minute idle CPU.
- Memory recovery after preview close/navigation.
- Shutdown with queued and active operations.

A secondary idle target candidate is average process CPU below 0.5% over five minutes on the reference system. This is not a current measurement.

## 11. Result template

| Field | Result |
|---|---|
| Commit/build identifier | Not measured |
| Windows version | Not measured |
| CPU/RAM/GPU | Not measured |
| Release profile/features | Not measured |
| Dataset identifier | Not measured |
| Cold/warm startup | Not measured |
| Idle private working set | Not measured |
| Idle total working set | Not measured |
| Idle private bytes | Not measured |
| Typical private working set | Not measured |
| Active-browse private working set | Not measured |
| Peak working set | Not measured |
| Idle CPU average/peak | Not measured |
| Hash throughput | Not measured |
| Thumbnail latency/peak memory | Not measured |
| Notes | No application build exists |

## 12. Optimization discipline

Do not claim a budget is met until a Windows release-build measurement exists for that scenario. If a target is exceeded: reproduce, profile, identify the dominant allocation/cache/driver/SQLite/worker source, make one coherent change, rerun the same benchmark and report before/after values.

Do not weaken durability, hide memory in unmeasured GPU allocations or evict data in ways that make UI behavior unpredictable.
