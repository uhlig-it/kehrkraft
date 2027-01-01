# Changelog

All notable changes to this project will be documented in this file.

<!-- git-cliff: end of header -->
## [0.8.1] - 2027-01-01

### Other

- Put release asset globs on separate lines so they match

## [0.8.0] - 2027-01-01

### Added

- Show version and commit SHA in HTML and PDF footers

### Changed

- Anchor schedule preview dates to the current year

## [0.7.1] - 2027-01-01

### Fixed

- Open public PDF link in the same window
- Drop duplicated person name from breadcrumb

### Other

- Publish release checksums and pass the release tag to deploy

## [0.7.0] - 2026-12-31

### Added

- Wrap public PDF in site page with year navigation

### Changed

- *(deps)* Update softprops/action-gh-release digest to 76df9a0 (#52)
- *(deps)* Update rust crate chrono to v0.4.46 (#53)
- *(deps)* Update rust crate rustls to v0.23.49 (#54)
- *(deps)* Update rust crate tokio to v1.54.2 (#55)
- *(deps)* Update rust crate object_store to v0.14.3 (#56)
- *(deps)* Update softprops/action-gh-release digest to b8fc24e (#58)
- *(deps)* Update rust crate tokio to v1.55.0
- *(deps)* Update softprops/action-gh-release digest to 4b16ca3 (#60)
- *(deps)* Update rust to v1.101.0
- *(deps)* Update rust crate tokio to v1.55.1 (#62)

### Fixed

- *(deps)* Update rust crate fast_qr to 0.15

## [0.6.1] - 2026-12-12

### Added

- Multiple persons per ownership period with display names
- *(backup)* Use graviola for post-quantum TLS (#51)

### Changed

- *(deps)* Update rust crate rustls to v0.23.44 (#14)
- *(deps)* Update rust crate reqwest to v0.13.5 (#15)
- *(deps)* Update docker/setup-buildx-action digest to f87e599 (#17)
- *(deps)* Update rust crate object_store to v0.14.2 (#18)
- *(deps)* Update rust crate rand to v0.10.3 (#19)
- *(deps)* Update rust crate tokio to v1.53.2 (#21)
- *(deps)* Update actions/download-artifact digest to 9000827 (#22)
- *(deps)* Update actions/upload-artifact digest to cf430e0 (#23)
- *(deps)* Update rust to v1.99.0 (#20)
- *(deps)* Update rust crate rustls to v0.23.46 (#25)
- *(deps)* Update rust crate tokio to v1.53.3
- *(deps)* Update rust to v1.99.1 (#26)
- *(audit)* Ignore RUSTSEC-2026-0387 pending an age release (#30)
- *(audit)* Link the RUSTSEC-2026-0387 ignore to a tracking issue (#32)
- *(deps)* Update swatinem/rust-cache digest to d1527c8
- *(deps)* Update docker/login-action digest to 81c6f93
- *(deps)* Update rust crate tokio to v1.54.1
- *(deps)* Update docker/login-action digest to 8aa5831 (#34)
- *(deps)* Update softprops/action-gh-release digest to 8a0cd65 (#35)
- *(audit)* Ignore RUSTSEC-2026-0459 until sqlx allows libsqlite3-sys 0.39
- *(deps)* Update rust to v1.100.0
- *(deps)* Update rust crate rand to v0.10.4 (#38)
- *(deps)* Update rust crate regex to v1.13.2 (#39)
- *(deps)* Update rust crate sqlx to v0.9.1 (#40)
- *(deps)* Update rust to v1.100.1
- *(deps)* Update softprops/action-gh-release digest to 88b7839
- *(deps)* Update rust crate rustls to v0.23.47 (#46)
- *(deps)* Update rust crate rand to v0.10.5
- *(deps)* Update rust crate rustls to v0.23.48
- *(deps)* Update rust crate serde to v1.0.230

### Fixed

- *(deps)* Update rust crate rand to 0.10 (#11)
- *(deps)* Update rustls to 0.23.45 and bump docker action digests
- Keep owner person rows on one line and stack them on mobile
- Match the focus ring to the accent color and wrap the mobile topbar
- *(deps)* Bump three crates flagged by new RustSec advisories
- *(deps)* Update url and cookie for RustSec advisories (#42)
- *(deps)* Update rust crate age to 0.13
- *(renovate)* Notify on digest updates that cannot automerge (#47)

### Other

- Deploy via uhlig-it/infrastructure after a release
- Configure Renovate to assign minor and major updates for review
- Assign updates that require review to suhlig
- Replace tmuxinator with smug
- Fix project paths
- Drop RUSTSEC-2026-0387 ignore after age 0.13
- Drop RUSTSEC-2026-0459 ignore, move to libsqlite3-sys 0.40

## [0.6.0] - 2026-09-09

### Added

- Ask to end the previous ownership or tenancy on the day before when adding a new one
- Guard the current owner from deletion and warn before ending the chain
- Internationalize the UI with German/English and a language switcher
- Use Barlow in the Kehrwoche PDF like the web UI

### Changed

- Fix Renovate auto-merge for toolchain patches and action digest updates
- *(deps)* Update rust to v1.98.1 (#7)
- *(deps)* Update rust crate tokio to v1.53.1 (#9)
- *(deps)* Update softprops/action-gh-release digest to efb3536 (#2)
- Clean up changelog and drop the unreleased section

### Fixed

- *(deps)* Update rust crate tower-http to 0.7 (#12)
- *(deps)* Update rust crate base64 to 0.23 (#10)
- Make the release script resumable and refuse inconsistent release state

### Other

- Remove duplicates from changelog

## [0.5.1] - 2026-09-07

### Added

- Add iCal feed for the Kehrwoche schedule
- Polish resident links and PDF logo
- Expose rotation seed in the admin danger zone
- Make buildings editable including their Ansprechpartner
- Make the admin UI responsive on mobile
- Allow a single owner for an entire building
- Hourly encrypted S3 backups (port of sqlite-vault)
- Normalize owners, tenants and admins into people; enforce ownership structure

### Changed

- *(deps)* Update rust crate serde to v1.0.229 (#5)
- *(deps)* Update rust crate tracing-subscriber to v0.3.23 (#6)
- *(deps)* Update rust crate askama to v0.16.1 (#13)

### Fixed

- Accept apartment edit form without owner fields
- Fixup! Update TODOs
- Renumber backup canary migration to 0006

### Other

- Fix Renovate lookup for rustsec/audit-check pin
- Remove plan that was long implemented
- Fix release script

## [0.4.0] - 2026-09-06

### Added

- Add iCal feed for the Kehrwoche schedule
- Polish resident links and PDF logo
- Expose rotation seed in the admin danger zone

### Fixed

- Accept apartment edit form without owner fields

## [0.3.0] - 2026-09-06

### Added

- [**breaking**] Rework cleaning rotation for fairness and stability
- Redesign admin UI and localize it to German
- Balanced two-column Kehrwoche PDF with logo and QR code
- [**breaking**] Enforce validation in the database layer

### Changed

- Keep migration files byte-stable in pre-commit hooks
- Update TODOs
- Make tmuxinator paths relative to work from wtg worktrees
- Release 0.3.0

### Fixed

- Persist dev port across restarts and fall back when it is taken
- Fixup! chore: Update TODOs

## [0.2.0] - 2026-09-05

### Added

- Reorder apartments manually via drag handle
- Use hx-confirm for delete confirmations
- Add demo mode that disables auth and shows a banner

### Changed

- Add pre-commit hooks
- Add tmuxinator config
- Rework apartment drag reorder to the htmx Sortable.js pattern
- [**breaking**] Namespace Kehrkraft env vars with KEHRKRAFT_ prefix

### Other

- Render the actually running program version
- Release v0.2.0

## [0.1.0] - 2026-09-04

### Added

- Initial release: building, apartment, owner, and tenancy management, with at-most-one active ownership per apartment.
- Weekly rotation plans with CRUD and validations.
- Scheduling engine that assigns apartments/owners to weeks with conflict detection.
- Public PDF generation of the rotation schedule (Kehrwoche) via Typst, served from a secret per-building URL.
- Admin authentication via HTTP Basic Auth.
- SQLite persistence with embedded migrations; all tests run against fresh in-memory databases.
- Docker image bundling the app and the Typst CLI.
