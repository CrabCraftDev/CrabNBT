# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0](https://github.com/CrabCraftDev/CrabNBT/compare/v0.2.11...v0.3.0) - 2026-12-28

### Added

- [**breaking**] proper heterogeneous lists
- Gungraun benchmarking in CI
- Setup release-plz for easier releasing
- gungraun benchmarks
- implement Eq and Ord for NbtTag
- add non-serde roundtrips test file and adversarial data
- add SNBT serialisation ([#44](https://github.com/CrabCraftDev/CrabNBT/pull/44))
- Document feature flags

### Fixed

- Wrapper shaped compounds getting lost on a round trip
- use fallible Bytes::try_get_<primitive>
- Run CI with `full` flag instead of --all-features to skip the `nightly` flag

### Other

- Improve heterogeneous list support code
- Better naming in size hints
- Return Cow in get_nbt_string to avoid allocating where unnecesary
- Remove `bytes` crate
- Fix clippy lint
- Run cargo fmt
- Add benchmark for snbt serialisation
- Move `serialize_str_into` to `utils.rs`
- reuse allocs in serialization
- allow unused struct warnings in `test_data_definitions.rs`
- Use simd java string decoding
