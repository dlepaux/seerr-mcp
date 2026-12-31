## [1.6.0](https://github.com/dlepaux/seerr-mcp/compare/v1.5.1...v1.6.0) (2026-12-31)

### Features

* **messages:** ask for a request in a full sentence ([#44](https://github.com/dlepaux/seerr-mcp/issues/44)) ([7706460](https://github.com/dlepaux/seerr-mcp/commit/7706460d27219757edb10bb75d9d8d6391456de2))

## [1.5.1](https://github.com/dlepaux/seerr-mcp/compare/v1.5.0...v1.5.1) (2026-12-28)

### Bug Fixes

* **tools:** my_requests says when older requests are left out ([#43](https://github.com/dlepaux/seerr-mcp/issues/43)) ([cc9d0cb](https://github.com/dlepaux/seerr-mcp/commit/cc9d0cbf683e196ae21a4b0637fb05411de8a923))

## [1.5.0](https://github.com/dlepaux/seerr-mcp/compare/v1.4.11...v1.5.0) (2026-12-28)

### Features

* **metrics:** count what each tool call came to (HER-124) ([8a45b50](https://github.com/dlepaux/seerr-mcp/commit/8a45b50aeb046e9147d97dca7e11b201bcacf6a2))

## [1.4.11](https://github.com/dlepaux/seerr-mcp/compare/v1.4.10...v1.4.11) (2026-12-28)

### Bug Fixes

* say when a search has more matches, and give the next ones ([#42](https://github.com/dlepaux/seerr-mcp/issues/42)) ([1bb4179](https://github.com/dlepaux/seerr-mcp/commit/1bb4179f999dc3688e42bfadc59384a28f6b07fd))

## [1.4.10](https://github.com/dlepaux/seerr-mcp/compare/v1.4.9...v1.4.10) (2026-12-27)

### Bug Fixes

* end an unanswered confirmation with a clear reply, never a hung call ([#41](https://github.com/dlepaux/seerr-mcp/issues/41)) ([047b009](https://github.com/dlepaux/seerr-mcp/commit/047b00934e0a90874230da79c86ece5d308ab131))

## [1.4.9](https://github.com/dlepaux/seerr-mcp/compare/v1.4.8...v1.4.9) (2026-11-19)

## [1.4.8](https://github.com/dlepaux/seerr-mcp/compare/v1.4.7...v1.4.8) (2026-11-19)

## [1.4.7](https://github.com/dlepaux/seerr-mcp/compare/v1.4.6...v1.4.7) (2026-11-01)

### Bug Fixes

* **search:** check the title on the web before the last try, and suggest at the end ([1ef6eab](https://github.com/dlepaux/seerr-mcp/commit/1ef6eabba0c78f7834167a5628b4d5097ab1ce5a))

## [1.4.6](https://github.com/dlepaux/seerr-mcp/compare/v1.4.5...v1.4.6) (2026-11-01)

### Bug Fixes

* **search:** have the model recover from a misremembered title (HER-64) ([0147e65](https://github.com/dlepaux/seerr-mcp/commit/0147e65910e1db2fca03b25504c4ab21dc0b7df6))

## [1.4.5](https://github.com/dlepaux/seerr-mcp/compare/v1.4.4...v1.4.5) (2026-10-31)

### Performance Improvements

* shorten what seerr-mcp sends the model on every call (HER-59) ([f8d2622](https://github.com/dlepaux/seerr-mcp/commit/f8d262207b256d34f5deb3e727c1879691c6ef61))

## [1.4.4](https://github.com/dlepaux/seerr-mcp/compare/v1.4.3...v1.4.4) (2026-10-29)

## [1.4.3](https://github.com/dlepaux/seerr-mcp/compare/v1.4.2...v1.4.3) (2026-10-22)

## [1.4.2](https://github.com/dlepaux/seerr-mcp/compare/v1.4.1...v1.4.2) (2026-10-21)

### Bug Fixes

* tell the model to stop once its retry also misses ([a789a9e](https://github.com/dlepaux/seerr-mcp/commit/a789a9e83fe9552d48f22410a19e41969ea1bae2))

## [1.4.1](https://github.com/dlepaux/seerr-mcp/compare/v1.4.0...v1.4.1) (2026-10-21)

### Bug Fixes

* bound the retries a search miss invites ([4ea3b24](https://github.com/dlepaux/seerr-mcp/commit/4ea3b24ab8b3e1829e7b10230316b3b30d75df5b))

## [1.4.0](https://github.com/dlepaux/seerr-mcp/compare/v1.3.3...v1.4.0) (2026-10-21)

### Features

* confirm a request in the language the person wrote in ([#7](https://github.com/dlepaux/seerr-mcp/issues/7)) ([cef334b](https://github.com/dlepaux/seerr-mcp/commit/cef334b07f1a6affe3913c73b68168c9eacd2a79))

## [1.3.3](https://github.com/dlepaux/seerr-mcp/compare/v1.3.2...v1.3.3) (2026-10-20)

## [1.3.2](https://github.com/dlepaux/seerr-mcp/compare/v1.3.1...v1.3.2) (2026-10-19)

### Bug Fixes

* tell the model the action tool asks the person itself ([bf2ac5a](https://github.com/dlepaux/seerr-mcp/commit/bf2ac5ae434bfa293c7d7d8b15fa90b2150b8a86))

## [1.3.1](https://github.com/dlepaux/seerr-mcp/compare/v1.3.0...v1.3.1) (2026-10-19)

## [1.3.0](https://github.com/dlepaux/seerr-mcp/compare/v1.2.2...v1.3.0) (2026-10-19)

### Features

* read every sentence a person sees from per-language JSON files ([4736c59](https://github.com/dlepaux/seerr-mcp/commit/4736c59408c7fc7e1224b5e06fa1e938f38e8c69))

## [1.2.2](https://github.com/dlepaux/seerr-mcp/compare/v1.2.1...v1.2.2) (2026-10-19)

### Bug Fixes

* **docker:** label the image with its own description, not the repository's About text ([d312274](https://github.com/dlepaux/seerr-mcp/commit/d312274b3f9db2b8662dba18535fed83b8bf2929))

## 1.2.1 (2026-10-18)

## 1.2.0 (2026-10-18)

### Features

* **search:** retry a miss without its trailing year and say what to try next
* **search:** show each hit's French and English titles, and its original

## 1.1.1 (2026-10-17)

### Bug Fixes

* **seerr:** percent-encode search queries strictly, so multi-word searches work

## 1.1.0 (2026-10-16)

### Features

* ask and answer in the person's language only

## 1.0.3 (2026-10-14)

### Bug Fixes

* **deps:** rustls 0.23.46 for RUSTSEC-2026-0346 to 0349
* **release:** rebuild the image so its OCI version label reads the release, not "latest"

## 1.0.2 (2026-10-13)

### Bug Fixes

* **notify:** post to a per-person Hermes route, ready-<profile>, so two people can be told

## 1.0.1 (2026-10-13)

### Bug Fixes

* **docker:** install the cross target into the pinned toolchain, so the arm64 image builds on x64 runners

## 1.0.0 (2026-10-13)

### Features

* seerr-mcp, so each household member can search and request films in Seerr as themselves
