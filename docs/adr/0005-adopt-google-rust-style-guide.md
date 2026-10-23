# ADR-0005: Adopt Google Rust Style Guide

- **Status:** Accepted
- **Date:** 2026-10-23

## Context

As `ncdu-rs` grows across scanning, tree indexing, UI rendering, event handling, and CLI parsing, establishing unambiguous, idiomatic engineering conventions is essential for codebase readability, safety, and maintainability. Without explicit standards, code reviews can encounter friction over formatting, naming, error propagation, and unsafe code invariants.

While ADR-0001 noted high-level adherence to Google's style conventions, a dedicated decision record is needed to clearly specify the adopted standards, delineate library versus application scope, clarify error handling and unsafe code rules, and guide future development.

## Decision

Formally adopt [Google's Rust Style Guide](https://google.github.io/styleguide/rustguide.html) as the primary style and design standard for `ncdu-rs`.

### Relationship to Foundation Guides

Google's guide explicitly supplements and builds upon the official [Rust Style Guide](https://doc.rust-lang.org/nightly/style-guide/) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/). Where Google's guide does not specify a rule, the official Rust standards apply.

### Scope (Library vs. Application)

Per Google's guide, API design rules are strictly binding for library code (`ncdu_rs`), while application binaries (`ncdu-rs` / `main.rs`) follow them as strong guidance. Internal module interfaces adhere to library conventions to preserve modularity and testability.

### Key Normative Standards

1. **Formatting & Layout:**
   - Standard `rustfmt` formatting is adhered to using Google's recommended configuration: `max_width = 100`, `hex_literal_case = Lower`, and `format_macro_matchers = true`.
   - Code line length must not exceed 100 columns.
   - `#[rustfmt::skip]` is strictly restricted to cases requiring manual alignment (such as matrix literals or tabular data) or machine-generated code, never for personal stylistic preferences.

2. **Error Handling & Reporting:**
   - Error types are chosen based on the API contract:
     * Use `Option<T>` for simple absence or failure where error details are unnecessary.
     * Use `Result<T, E>` for recoverable operations where callers require failure context.
     * Use `panic!` only for unrecoverable internal logic bugs, violated contract preconditions, or broken invariants.
   - Prefer `expect("...")` over bare `unwrap()` to document the invariant or reason why a value must be present.
   - Prefer pattern matching (`match`, `if let`, `let-else`) or combinator pipelines over check-then-unwrap patterns.
   - *Project Extension:* In terminal event loops and interactive UI rendering paths, propagate recoverable errors or log them gracefully rather than crashing the interactive TUI session.

3. **Unsafe Code & Invariants:**
   - Do not use `unsafe` unless no safe alternative exists.
   - Isolate unsafe operations inside small, safe abstractions separated from high-level business logic.
   - Accompany all `unsafe` blocks and functions with a `// SAFETY:` comment explicitly detailing why invariants hold.
   - Provide a technical justification answering "why not safe?" (and include benchmark measurements if the justification is performance).
   - *Project Extension:* All unsafe abstractions must be thoroughly validated with automated unit tests.

4. **Imports & Scoping:**
   - Avoid glob imports (`use foo::*`), except for `use super::*` within `#[cfg(test)]` modules and standard prelude/macro scenarios.
   - Maintain module-level import granularity (`imports_granularity = Module` / one module per `use` statement).
   - Qualify top-level module function calls with their module name (e.g., `fs::read(...)` rather than importing and calling `read(...)`).

5. **Type Design & Idioms:**
   - Prefer domain-specific `enum`s over boolean parameters in APIs to provide clarity at call sites.
   - Implement standard traits (`From`, `Into`, `Display`, `Default`, `AsRef`) when necessary, avoiding premature or speculative trait implementations.
   - Avoid unnecessary reference counting (`Rc`/`Arc`) where clear borrowing and ownership hierarchies suffice.

6. **Documentation:**
   - Document public APIs and critical data structures with rustdoc comments (`///`).
   - Explicitly document `# Panics` sections whenever an API can panic, and `# Errors` for fallible functions.

## Consequences

- **Consistency & Maintainability:** Uniform conventions across all modules reduce cognitive load and simplify onboarding.
- **Review Efficiency:** Objective guidelines eliminate stylistic disputes during code review.
- **Incremental Adoption:** Existing codebase history contains legacy formatting and unwrap usages (e.g. in `src/app.rs` and `src/ui/browser.rs`) that do not yet fully conform; compliance will be achieved incrementally through active development and refactoring without unnecessary mass-reformatting commits.
- **Tooling Alignment:** Provides clear standards for automated linting (`cargo clippy`) and formatting checks.

## Alternatives considered

- **Official Rust Style Guide & API Guidelines Alone:** While essential foundations, adopting Google's Rust Style Guide provides concrete decisions on imports, module qualification, explicit error contracts, and unsafe code justification.
- **Ad-hoc Project Style:** Incurred high friction during reviews and risk of stylistic drift across modules.

## References

- [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html)
- [Official Rust Style Guide](https://doc.rust-lang.org/nightly/style-guide/)
- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- [ADR-0001: Record architecture decisions](0001-record-architecture-decisions.md)
- [ADR Index](README.md)
- [`Requirements.md`](../../Requirements.md)
