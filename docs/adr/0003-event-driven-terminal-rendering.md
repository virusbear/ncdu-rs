# ADR-0003: Event-driven terminal rendering

- **Status:** Accepted
- **Date:** 2026-10-23

## Context

The terminal UI must remain responsive to keyboard and resize events while scanning can continue in the background. Redrawing continuously while the browser is idle would waste CPU, whereas blocking indefinitely would delay scan progress, status expiry, or animated scanning feedback.

## Decision

Use a single event-driven loop in `src/main.rs`. The loop updates application state, draws only when a redraw is needed (or while scanning requires progress updates), and waits with `crossterm::event::poll`. Poll timeouts vary by state: scanning uses a short interval for progress feedback, active status messages wait until their expiration, and an idle browser uses a relaxed timeout. Key presses and terminal resize events request a redraw.

## Consequences

Idle browsing avoids a busy render loop and therefore reduces unnecessary CPU consumption. Input, resize, scan completion, and transient status messages remain responsive. The loop must explicitly mark every state change that affects the screen as requiring a redraw, and scanning intentionally performs periodic work even without user input.

## Alternatives considered

- **Continuous fixed-rate rendering:** simpler timing semantics, but consumes CPU while the browser is idle.
- **Blocking indefinitely for input:** efficient when idle, but cannot provide timely scanning progress or clear expiring status messages.
- **Separate render thread:** could isolate timing, but adds synchronization and lifecycle complexity without a current need.

## References

- [`src/main.rs`](../../src/main.rs)
- [`src/app.rs`](../../src/app.rs)
- [`src/ui/mod.rs`](../../src/ui/mod.rs)
