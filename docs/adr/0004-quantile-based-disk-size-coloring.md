# ADR-0004: Quantile-based disk-size coloring

- **Status:** Accepted
- **Date:** 2026-10-23

## Context

Fixed size thresholds are useful for absolute disk-usage inspection, but they provide poor visual contrast when all entries in a directory are much smaller or much larger than those thresholds. The browser also supports both allocated disk usage and apparent size, so coloring must use the same size representation the user is viewing.

## Decision

Use quantile-based coloring as the default browser mode. For the non-empty items in the current directory, calculate P50, P95, and P99 from the active size representation (allocated disk usage or apparent size). Style sizes at or below P50 green, sizes above P50 and below P99 yellow, and sizes at or above P99 light red/red with a bold modifier. The quantile implementation must handle empty and single-item directories safely.

Retain the existing fixed-threshold scheme as `Classic`: sizes at least 1 GiB are red and bold, sizes at least 50 MiB are yellow, and smaller sizes are green. Expose the choice through a case-insensitive `--color-mode <quantile|classic>` CLI option, defaulting to `Quantile`, and provide a hidden browsing-mode keyboard toggle with transient status feedback. Document the shortcut in the help modal without adding another footer hint.

## Consequences

Relative outliers are visible regardless of a directory’s absolute scale, while users can switch to absolute thresholds when that is more useful. Quantiles must be recalculated when the active directory, filter, or size representation changes, and the rendering path gains a small amount of per-view computation. Keeping Classic preserves the established behavior for users who rely on fixed thresholds and provides a straightforward fallback for comparison.

## Alternatives considered

- **Fixed thresholds only:** predictable for absolute sizes, but lacks useful contrast across differently scaled directories.
- **Global quantiles for the whole scan:** difficult to interpret in a local directory view and less responsive to the user’s current context.
- **A permanently visible mode control:** would make the footer busier; a CLI option plus help-documented hidden toggle keeps the common UI compact.

## References

- [`src/format.rs`](../../src/format.rs)
- [`src/ui/browser.rs`](../../src/ui/browser.rs)
- [`src/ui/modals.rs`](../../src/ui/modals.rs)
- [`Requirements.md`](../../Requirements.md)
