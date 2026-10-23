# ADR-0002: Arena/vector filesystem tree

- **Status:** Accepted
- **Date:** 2026-10-23

## Context

A disk-usage analyzer may represent a very large number of filesystem entries. Per-entry heap allocations and pointer-heavy structures would increase memory usage and reduce locality during traversal and rendering. The application also needs stable, compact identifiers for parent/child relationships.

## Decision

Represent the scanned filesystem as an arena-style tree in `src/tree.rs`. `FsTree::nodes` stores compact, copyable `FsNode` values contiguously in a `Vec`; nodes refer to their parent, first child, and next sibling by `NodeId`/integer indices. Store node names in one contiguous `StringArena` byte buffer and retain offsets and lengths in each node. Keep disk usage, apparent size, item counts, and filesystem flags on the node.

## Consequences

The representation minimizes per-entry allocation overhead, improves cache locality for sequential access, and makes identifiers inexpensive to copy. Child insertion and indexed lookup are simple and predictable, while parent/sibling indices preserve the hierarchy without pointer ownership complexity. Names require offset/length management, and indices must not outlive or be interpreted against a different tree; the tree therefore owns both the node and name arenas.

## Alternatives considered

- **Pointer-based object tree:** more direct navigation, but higher allocation overhead and poorer locality for large scans.
- **One owned `String` per node:** simpler lifetime management, but duplicates allocation metadata and increases fragmentation.
- **A flat list without links:** compact, but would make hierarchical navigation and ancestor aggregation less direct.

## References

- [`src/tree.rs`](../../src/tree.rs)
- [`README.md`](../../README.md)
- [ADR-0006: Evaluate string deduplication](0006-evaluate-string-deduplication.md)
