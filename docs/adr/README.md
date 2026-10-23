# Architecture Decision Records

This directory contains the project’s Architecture Decision Records (ADRs). ADRs capture decisions that affect the structure, behavior, or long-term maintenance of `ncdu-rs`, including the context in which each decision was made and its consequences.

## Process

1. Copy [`template.md`](template.md) to the next available four-digit number, followed by a short kebab-case title (for example, `0005-new-decision.md`).
2. Set the status and date, then describe the context, decision, consequences, and relevant alternatives or references.
3. Keep the record focused on one architectural decision. Update an existing ADR when its decision changes; do not silently rewrite history.
4. Link related ADRs when a decision supersedes or depends on another one.
5. Use `Accepted`, `Proposed`, `Deprecated`, or `Superseded` as the status values. Add a link to the replacing ADR when using `Superseded`.

ADRs are reviewed with the code changes they describe. The project follows [Google’s Rust Style Guide](https://google.github.io/styleguide/rustguide.html) for Rust code; an ADR may document an intentional, documented exception.

## Index

| ADR | Title | Status |
| --- | --- | --- |
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-arena-vector-filesystem-tree.md) | Arena/vector filesystem tree | Accepted |
| [0003](0003-event-driven-terminal-rendering.md) | Event-driven terminal rendering | Accepted |
| [0004](0004-quantile-based-disk-size-coloring.md) | Quantile-based disk-size coloring | Accepted |
| [0005](0005-adopt-google-rust-style-guide.md) | Adopt Google Rust Style Guide | Accepted |
| [0006](0006-evaluate-string-deduplication.md) | Evaluate string deduplication | Accepted |

## Format

Files use Markdown and follow the structure in [`template.md`](template.md): `Status`, `Date`, `Context`, `Decision`, and `Consequences`. The numeric prefix is permanent and establishes the order in which decisions were recorded; titles should remain stable and descriptive.
