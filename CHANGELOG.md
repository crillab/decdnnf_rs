# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [3.0.1] - 2026-12-09

### Changed

- Updated the `serde` dependency to version 1.0.230

## [3.0.0] - 2026-12-09

### Added

- Added support for evaluating Decision-DNNFs over arbitrary semirings, with the new public types `Semiring`, `Monoid`, `SemiringInteger` and `SemiringJSON`
- Added a `-s`/`--semiring` option to the `model-counting` command to specify a JSON file describing the semiring and literal weights to use
- Added `ModelCounter::set_semiring` and `ModelCounter::set_weights`
- Added UNSAT caches to the model finder and the model enumerator
- Added a basic check of semiring properties when reading a semiring from a JSON file
- Added a message in the `model-counting` command reporting the time spent

### Changed

- **Breaking**: `ModelCounter` is now generic over the type of the values it combines (`ModelCounter<'a, T>` with `T: SemiringItemType`); use `ModelCounter::<SemiringInteger>::new(..)` for plain model counting
- **Breaking**: `ModelCounter::global_count()` and `ModelCounter::count_from()` now return the semiring element type `T` instead of `rug::Integer`; use `as_finite_integer()`/`as_finite_integer_ref()` to get the integer count
- **Breaking**: `ModelSampler::new`, `DirectAccessEngine::new`, `OrderedDirectAccessEngine` and `EquivalentNodesMerging::search` now expect a `ModelCounter<SemiringInteger>`
- Improved code quality

### Fixed

- Fixed an issue with counting on floats in presence of assumptions
- Fixed an issue with assumptions in the presence of weights
- Fixed a bug with direct access that could occur in the presence of assumptions
- Fixed a potential edge case that could break decomposability when merging equivalent nodes involving different sets of variables in their children
- Fixed the model counter used for equivalence detection so that it now considers full models
- Fixed minor issues with semirings

## [2.0.0] - 2026-05-22

### Added

- Implemented a formula reducer based on node equivalency, exposed as the new `reduce-formula` command

### Removed

- **Breaking**: Removed the MPI feature
- **Breaking**: Removed enumeration via decision tree

### Changed

- Improved efficiency of equivalent node searching and merging
- Updated Cargo.toml and MSRV for release

## [1.1.2] - 2026-03-02

### Added

- Direct access and model sampling now handle assumptions

### Changed

- Refactored and changed interface for sampling and parallel enumeration in library
- forbid redefinition of assumptions

## [1.1.1] - 2026-02-18

### Fixed

- Fixed an issue with indices for direct access with lexicographic order
- Fixed an issue that could make sampler repeat some models

## [1.1.0] - 2026-02-04

### Added

- Added literals assumptions for model counting and model enumeration
- Added a writer for the d4 format
- Added a binary format (reader and writer)

### Changed

- Opened more functions to public API
- Improved documentation
- Improved code quality

## [1.0.0] - 2025-09-01

### Added

- Implemented a direct access engine
- Implemented a uniform sampler

## [0.1.1] - 2024-07-15

### Changed

- Integrated internal crate code inside the project

## [0.1.0] - 2024-07-15

### Added

- Implemented a model counter
- Implemented a model enumerator
- Implemented a compact model enumerator
- Implemented translation from the d4 format into the c2d format