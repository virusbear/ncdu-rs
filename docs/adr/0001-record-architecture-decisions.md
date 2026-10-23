# ADR-0001: Record architecture decisions

- **Status:** Accepted
- **Date:** 2026-10-23

## Context

Important design choices in `ncdu-rs` affect memory use, terminal responsiveness, filesystem scanning, and the user-visible interface. Without a durable record, the rationale for those choices is easy to lose as the implementation evolves.

## Decision

Use lightweight, numbered Markdown Architecture Decision Records in `docs/adr/`. Each record documents one decision with its status, context, decision, consequences, and relevant alternatives or references. Record the decision at the time it is made, and update its status or link a replacement ADR when it changes rather than silently rewriting history.

The project follows [Google’s Rust Style Guide](https://google.github.io/styleguide/rustguide.html) for Rust code unless a documented project constraint requires otherwise.

## Consequences

Architectural intent and trade-offs are reviewable alongside code and remain discoverable for future contributors. The ADR directory adds a small maintenance obligation: significant architectural changes must update an existing record or add a new one, and the index must remain current.

## Alternatives considered

- **Inline comments only:** useful for local implementation details, but insufficient for decisions spanning multiple modules or versions.
- **An external design wiki:** less discoverable and less tightly coupled to the code history than versioned repository files.

## References

- [ADR process](README.md)
- [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html)
- [ADR-0005: Adopt Google Rust Style Guide](0005-adopt-google-rust-style-guide.md)
