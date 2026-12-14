# Changelog

All notable changes to SigmaOS-first-boot are documented here.
This project follows a rolling-release model — no version tags.

## [Unreleased]
- Replaced log/env_logger with tracing/tracing-subscriber driven by SIGMAOS_LOG
- Added COMPONENT.toml with cross_references governance
- Added GitHub Actions CI (fmt/clippy/build/test/audit)
- Added wiki/ directory with Home, Architecture, Development, Changelog
- Added --defaults, --print-plan, --apply CLI flags
- Ensured atomic writes for all configuration output
