# Changelog

All notable changes to this template are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versioning is
MAJOR.MINOR.PATCH where MAJOR = breaking scaffold/gate changes for derived
projects.

## [Unreleased]

### Added

- Release profile canon: `strip = true` joins the release trio, plus
  `[profile.dev] opt-level = 1` and `[profile.bench] debug = true`.
  (OMNI-CORE "Release profile canon", audit 2026-12-09)
- Initial scaffold: monorepo layout, gates, devcontainers (image + nix),
  release flow. (ADR-0001, ADR-0002)
