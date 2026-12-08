# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.13.0](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.12.1...topcoat-core-v0.13.0) - 2026-12-08

### Other

- [**breaking**] redesign view logic for big performance gains ([#626](https://github.com/tokio-rs/topcoat/pull/626))
- rewrite benchmarks with new frameworks and visualization ([#613](https://github.com/tokio-rs/topcoat/pull/613))

## [0.12.0](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.11.0...topcoat-core-v0.12.0) - 2026-11-09

### Added

- [**breaking**] unify macro field parsing and use explicit mail views ([#583](https://github.com/tokio-rs/topcoat/pull/583))
- [**breaking**] require leading `cx: &Cx` and capture context in view macros ([#581](https://github.com/tokio-rs/topcoat/pull/581))
- [**breaking**] lenient macros ([#580](https://github.com/tokio-rs/topcoat/pull/580))
- [**breaking**] add formatting with `topcoat fmt` for all topcoat macros ([#579](https://github.com/tokio-rs/topcoat/pull/579))
- *(router)* route context with `#[route(with(...))]` ([#566](https://github.com/tokio-rs/topcoat/pull/566))
- *(core)* `iter_context::<T>(cx)` function to walk through shadowed context values ([#565](https://github.com/tokio-rs/topcoat/pull/565))
- *(core)* [**breaking**] unify `app_context` and `request_context` into one `context` ([#562](https://github.com/tokio-rs/topcoat/pull/562))

### Other

- [**breaking**] move more things into request context ([#593](https://github.com/tokio-rs/topcoat/pull/593))

## [0.11.0](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.10.0...topcoat-core-v0.11.0) - 2026-10-24

### Added

- *(l10n)* localization support with fluent ([#556](https://github.com/tokio-rs/topcoat/pull/556))
- *(core)* support `?` operator on Result<T, &topcoat::Error>, e.g. from #[memoize(as_ref)] ([#514](https://github.com/tokio-rs/topcoat/pull/514))

### Fixed

- *(runtime)* preserve edited form controls on rerender ([#513](https://github.com/tokio-rs/topcoat/pull/513))

## [0.10.0](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.9.0...topcoat-core-v0.10.0) - 2026-10-03

### Fixed

- non-deterministic macros ([#485](https://github.com/tokio-rs/topcoat/pull/485))
- *(cli)* dev server `live!` reload ([#481](https://github.com/tokio-rs/topcoat/pull/481))
- *(cli)* `cargo topcoat` not working ([#480](https://github.com/tokio-rs/topcoat/pull/480))
- *(core)* restore thiserror compatibility for Error ([#461](https://github.com/tokio-rs/topcoat/pull/461))

### Other

- restructure repository documentation ([#454](https://github.com/tokio-rs/topcoat/pull/454))

## [0.9.0](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.8.1...topcoat-core-v0.9.0) - 2026-09-24

### Added

- *(cli)* stateful hot reload ([#421](https://github.com/tokio-rs/topcoat/pull/421))
- *(view)* [**breaking**] new way to specify identities (`#[key(...)]` and `cx.keyed(...)`) ([#410](https://github.com/tokio-rs/topcoat/pull/410))
- *(core)* [**breaking**] make Error cheap to clone ([#396](https://github.com/tokio-rs/topcoat/pull/396))

### Other

- rewrite all docs 3 ([#439](https://github.com/tokio-rs/topcoat/pull/439))
- rewrite all docs ([#435](https://github.com/tokio-rs/topcoat/pull/435))
- upgrade syn to 3.0.6 ([#428](https://github.com/tokio-rs/topcoat/pull/428))
- *(router)* `RouteWithLayers`, `handle_inner` ([#426](https://github.com/tokio-rs/topcoat/pull/426))

## [0.7.0](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.6.2...topcoat-core-v0.7.0) - 2026-09-04

### Added

- [**breaking**] streaming SSR and `live!` + `emit!` regions ([#373](https://github.com/tokio-rs/topcoat/pull/373))
- *(core)* add pretty printing impls for all `syn` types, remove `prettyplease` ([#372](https://github.com/tokio-rs/topcoat/pull/372))

### Fixed

- *(core)* memoize + borrowed async arg fails with AsyncFnOnce lifetime error ([#371](https://github.com/tokio-rs/topcoat/pull/371))

## [0.6.0](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.5.0...topcoat-core-v0.6.0) - 2026-08-17

### Added

- *(core)* [**breaking**] add scoped context using `cx.with(...)` ([#338](https://github.com/tokio-rs/topcoat/pull/338))
- *(core)* use 128-bit hash instead of Clone and Eq for memoization ([#337](https://github.com/tokio-rs/topcoat/pull/337))
- *(core)* seal Cx on detach
- *(core)* [**breaking**] make Cx detachable, remove CxBuilder ([#322](https://github.com/tokio-rs/topcoat/pull/322))
- *(core)* [**breaking**] specify as_ref manually on memoized functions ([#310](https://github.com/tokio-rs/topcoat/pull/310))
- use #[track_caller] where appropriate ([#262](https://github.com/tokio-rs/topcoat/pull/262))

### Fixed

- *(core)* detect recursive memoized calls ([#278](https://github.com/tokio-rs/topcoat/pull/278))
- *(core)* keep macro bodies intact when formatting rust snippets ([#273](https://github.com/tokio-rs/topcoat/pull/273))

### Other

- *(router)* [**breaking**] replace handler structs with traits in preparation for href ([#346](https://github.com/tokio-rs/topcoat/pull/346))
- *(view)* add promoted str optimization to avoid allocations ([#330](https://github.com/tokio-rs/topcoat/pull/330))
- *(core)* [**breaking**] turn fnv1a hash into a struct and add 128-bit variant ([#327](https://github.com/tokio-rs/topcoat/pull/327))
- sort imports

## [0.5.0](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.4.0...topcoat-core-v0.5.0) - 2026-07-27

### Added

- *(router)* server-sent events ([#218](https://github.com/tokio-rs/topcoat/pull/218))
- *(mail)* email prototype ([#216](https://github.com/tokio-rs/topcoat/pull/216))

## [0.2.0](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.1.3...topcoat-core-v0.2.0) - 2026-07-19

### Other

- add annotations to show feature flags in docs.rs ([#127](https://github.com/tokio-rs/topcoat/pull/127))

## [0.1.2](https://github.com/tokio-rs/topcoat/compare/topcoat-core-v0.1.1...topcoat-core-v0.1.2) - 2026-07-17

### Added

- add optional context accessors ([#115](https://github.com/tokio-rs/topcoat/pull/115))

## [0.0.1](https://github.com/tokio-rs/topcoat/releases/tag/topcoat-core-v0.0.1) - 2026-07-14

### Other

- initial release
