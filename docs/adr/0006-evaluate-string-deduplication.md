# ADR-0006: Evaluate string deduplication

- **Status:** Accepted
- **Date:** 2026-10-23

## Context

In `ncdu-rs`, filesystem hierarchy nodes are stored in an arena-based tree (`src/tree.rs`, [ADR-0002](0002-arena-vector-filesystem-tree.md)). Each node is represented by a compact 48-byte `FsNode` struct, and node filenames are sequentially appended to a contiguous `StringArena` byte buffer (`Vec<u8>`).

In common filesystem workloads (such as deep `node_modules` trees, large multi-crate Rust monorepos, and Linux kernel source trees), identical directory and file names recur frequently (e.g., `index.js`, `mod.rs`, `Makefile`, `package.json`, `Cargo.toml`, `src`, `lib`, `test`). Storing duplicate strings sequentially consumes additional arena bytes.

To determine whether runtime string deduplication (via hash-indexed lookup) should be introduced into the scanning pipeline, an empirical and quantitative evaluation was conducted to measure memory savings, hash table allocation overhead, and CPU throughput impact across varied realistic directory profiles.

## Evaluation Methodology & Platform

An empirical evaluation suite was implemented and benchmarked on Linux x86_64 in release mode across multiple synthetic and sampled filesystem distributions with 100,000 entries each:
1. **Node.js / npm (`node_modules`)**: High redundancy workload (>99% duplicates) with recurring package manifests, build scripts, and common module files.
2. **Large Rust Monorepo / Multi-crate**: High redundancy (~99% duplicates) with repeated crate file structures (`lib.rs`, `mod.rs`, `Cargo.toml`, `error.rs`).
3. **Linux Kernel C Tree**: High redundancy (~99% duplicates) with shared C headers, Kconfig, and subsystem Makefiles.
4. **System Root (`/usr`, `/var`, `/etc`)**: Standard system distribution (~98% duplicates) with shared library versions, configuration folders, and documentation directories.
5. **Unique Assets / Media (UUID/Hash)**: Worst-case distribution (0% duplicates) with unique file names and content hashes.

### Metrics & Measurements

The evaluation measured:
- **Baseline Arena memory**: Actual allocated capacity and used bytes of contiguous `StringArena` (`Vec<u8>`).
- **Live deduplication memory**: Total memory during tree construction, comprising deduplicated arena capacity, hash map bucket capacity (control bytes + key-value slots), and heap allocations for keys in the hash index.
- **Post-scan memory**: Persistent arena memory after tree building finishes and the ephemeral hash map index is dropped and shrunk.
- **Ingestion CPU throughput**: Name insertion rate in million operations per second (M ops/sec) and total insertion elapsed time in milliseconds.

*Note on measurement scope:* Ingestion throughput microbenchmarking isolates CPU name insertion and hashing. In end-to-end scanning, total wall-clock time is primarily governed by filesystem metadata syscalls (`lstat`, `getdents64`), kernel cache traversal, and disk I/O latency.

## Quantitative Findings

The empirical evaluation produced the following key results across 100,000 entries per profile:

| Workload Profile | Duplicate Rate | Baseline Arena (Allocated / Used) | Dedup Live RAM (Arena + Map) | Dedup Post-Scan RAM | Live RAM Delta | Post-Scan RAM Savings | Baseline Throughput | Dedup Throughput | Insertion Slowdown |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Node.js (`node_modules`)** | 99.5% | 1,024 KB / 980 KB | 1,259.6 KB (1,024 KB + 235.6 KB) | 4.6 KB | -23.0% (Penalty) | **+99.5%** | 136.9 M ops/s (0.73 ms) | 41.8 M ops/s (2.39 ms) | 3.28x |
| **Rust Monorepo** | 99.0% | 2,048 KB / 1,340 KB | 1,278.5 KB (1,024 KB + 254.5 KB) | 23.5 KB | +37.6% (Savings) | **+98.2%** | 104.7 M ops/s (0.96 ms) | 34.9 M ops/s (2.86 ms) | 3.00x |
| **Linux Kernel C Tree** | 99.3% | 1,024 KB / 964 KB | 1,267.1 KB (1,024 KB + 243.1 KB) | 12.1 KB | -23.7% (Penalty) | **+98.7%** | 154.7 M ops/s (0.65 ms) | 41.4 M ops/s (2.41 ms) | 3.73x |
| **System Root (`/usr`, etc.)** | 98.0% | 1,024 KB / 779 KB | 1,275.6 KB (1,024 KB + 251.6 KB) | 20.6 KB | -24.6% (Penalty) | **+97.4%** | 270.9 M ops/s (0.37 ms) | 42.2 M ops/s (2.37 ms) | 6.42x |
| **Unique Assets (UUID/Hash)** | 0.0% | 4,096 KB / 2,246 KB | 10,038.1 KB (4,096 KB + 5,942.1 KB) | 2,246.0 KB | -145.1% (Severe Penalty) | **+0.0%** | 57.2 M ops/s (1.75 ms) | 6.4 M ops/s (15.56 ms) | 8.90x |

### Key Observations

1. **Relative Memory Impact**: Each `FsNode` consumes 48 bytes (4.69 MB for 100,000 nodes). Baseline string storage consumes only ~1.0–2.2 MB. String storage is thus already a minor fraction (~17–32%) of overall tree memory.
2. **Live Scanning Overhead**: Maintaining a deduplication lookup table during active scanning introduces significant heap metadata and hash bucket overhead. In worst-case scenarios (unique filenames), live memory more than doubles (from 4.1 MB to 10.0 MB, a 145% memory penalty).
3. **Post-Scan Compaction**: If the lookup map is treated as ephemeral and discarded upon scan completion, post-scan string memory achieves 97–99% reduction on redundant trees (saving ~1 MB per 100k nodes).
4. **CPU Overhead**: Deduplication reduces name insertion throughput by 3x to 9x due to string hashing, bucket lookups, and pointer indirection. Contiguous slice copying into `StringArena` remains significantly more cache-friendly and branch-free.

## Decision

1. **Reject string deduplication for production**: String deduplication does not provide net performance or memory benefits. The production scanner and filesystem tree retain contiguous, non-deduplicated sequential storage (`StringArena`) to guarantee predictable memory bounds, maximum ingestion speed, and zero worst-case memory inflation on arbitrary filesystems.
2. **Remove exploratory test harness**: Following completion of the architectural evaluation, the exploratory test harness (`tests/string_dedup_eval.rs`) has been cleanly removed from the repository to prevent dead code and unnecessary maintenance overhead. Production invariants (e.g. `FsNode` 48-byte layout and `StringArena` clamping) remain covered by unit tests in `src/tree.rs`.

## Consequences

- **Positive**:
  - Scanning throughput remains maximized with minimal CPU overhead and optimal cache locality.
  - Predictable, bounded memory consumption without risk of severe memory inflation on unique or high-entropy datasets.
  - Clean and maintainable codebase free of dead exploratory benchmark artifacts.
- **Negative / Trade-offs**:
  - Highly redundant filesystem trees (`node_modules`) retain duplicate name strings (~1 MB extra memory per 100k nodes), which is negligible on modern systems.

## Alternatives considered

- **Always-on deduplication during scan**: Rejected because worst-case memory inflation (+145% live memory on unique files) conflicts with predictable resource utilization.
- **Ephemeral post-scan deduplication pass**: Rejected because saving ~1 MB on large trees does not justify additional code complexity and scanner post-processing latency.
- **Global intern pool (`string-interner` / `lasso`)**: Rejected to avoid external dependency bloat and memory overhead.

## References

- [`src/tree.rs`](../../src/tree.rs)
- [`docs/adr/0002-arena-vector-filesystem-tree.md`](0002-arena-vector-filesystem-tree.md)
- [`Requirements.md`](../../Requirements.md)
