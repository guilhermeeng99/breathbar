# ADR-0008: macOS 14+, Apple Silicon only

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

Some APIs differ on Intel (no performance levels, different CPU tick paths) and
older macOS versions lack `SMAppService` conveniences and recent WebKit settings.
Supporting them multiplies testing for a small audience.

## Decision

Minimum **macOS 14 Sonoma**, **arm64 only** (`aarch64-apple-darwin`).

## Consequences

Simpler code and CI. Intel support may be reconsidered if there is demand.
