# Changelog

All notable user-facing changes. Format based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- Project documentation: vision, requirements, health model, UX spec,
  architecture, ADRs, roadmap and development process.
- Menu bar item and panel (SPEC-0002): Breathbar lives only in the menu bar; its
  icon opens a small panel under it (also over full-screen apps), which closes
  on a click outside, Esc or another click. Opening the app again from Finder
  shows the panel. The panel has a Quit button.
- Project scaffold (SPEC-0001): Tauri 2 + React + TypeScript app that builds and
  shows a placeholder window in Portuguese or English. No user-facing features yet.
- ADR-0011: free distribution (self-signed, not notarized); no public release
  before v1.0.0.
