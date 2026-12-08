# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.13.0](https://github.com/tokio-rs/topcoat/compare/topcoat-l10n-macro-v0.12.1...topcoat-l10n-macro-v0.13.0) - 2026-12-08

### Other

- [**breaking**] redesign view logic for big performance gains ([#626](https://github.com/tokio-rs/topcoat/pull/626))

## [0.12.0](https://github.com/tokio-rs/topcoat/compare/topcoat-l10n-macro-v0.11.0...topcoat-l10n-macro-v0.12.0) - 2026-11-09

### Added

- [**breaking**] require leading `cx: &Cx` and capture context in view macros ([#581](https://github.com/tokio-rs/topcoat/pull/581))
- [**breaking**] unify macro syntax ([#571](https://github.com/tokio-rs/topcoat/pull/571))
- *(router)* route context with `#[route(with(...))]` ([#566](https://github.com/tokio-rs/topcoat/pull/566))

## [0.11.0](https://github.com/tokio-rs/topcoat/compare/topcoat-l10n-macro-v0.0.0...topcoat-l10n-macro-v0.11.0) - 2026-10-24

### Added

- *(l10n)* localization improvements, date and time support, number formatting feature flag ([#559](https://github.com/tokio-rs/topcoat/pull/559))
- *(l10n)* localization support with fluent ([#556](https://github.com/tokio-rs/topcoat/pull/556))
