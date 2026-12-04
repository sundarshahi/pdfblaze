# Stability and upgrades

What you can rely on when you update pdfblaze, what a release may change and how you hear about
what goes away. The reasons are in [ADR 5](adr/0005-public-api-and-deprecations.md).

## Versions

pdfblaze follows [Semantic Versioning](https://semver.org). The binary, the Rust crate and the
worker protocol are released together, with one version number.

- **Before 1.0**, a minor release such as 0.2.0 could change the API. The
  [changelog](../CHANGELOG.md) lists every such change under *Changed* or *Removed*, with what
  to do instead, and [UPGRADING.md](../UPGRADING.md) collects those that matter for an update
  to 1.0.
- **From 1.0 on**, only a major release (2.0) breaks the API. Minor releases (1.1) add to it and
  may deprecate parts of it; patch releases (1.0.1) fix bugs. `^1.0` is safe.

Security fixes may break what relied on the hole, in any release.

## What is covered

What these pages describe is the public API:

- **Rust:** the crate `pdfblaze` with the types it exports and its features ([Rust library](rust.md)),
  see [below](#the-rust-crate). The other crates of the repository are internal and change in
  any release.
- **Command line:** the commands, options, defaults and exit codes of [Command line](cli.md), and
  the format of diagnostics lines. Not the text of `--help`, of error messages or of `--timings`.
- **Worker protocol:** protocol 1 of [Worker protocol](protocol.md). Within a protocol number,
  new fields and values may come; a client ignores fields it does not know. A new number comes
  only with a major release, so every binary of a major speaks the same protocol. A binary of
  another release with the same protocol ignores options newer than itself.
- **CSS:** the [extensions](extensions.md) with the `-pdfblaze-` prefix.
- **Not the C library.** The [C library](ffi.md) is experimental: its functions and options may
  change in any release ([ADR 8](adr/0008-c-library-experimental.md)).
- **Diagnostics:** the codes, such as `css.invalid-value`, and what they mean
  ([Troubleshooting](troubleshooting.md#read-diagnostics)), and the three severities `info`,
  `warning` and `error`. Not their messages, and not which severity a diagnostic has: a minor
  release may turn a warning into an error or the other way round.

A minor release may add methods, enum variants, options, protocol fields, extensions and
diagnostics codes. If you `match` over an enum of pdfblaze, give it a `_` arm.

## The Rust crate

`pdfblaze` is not published on crates.io: use it as a Git dependency pinned to a release tag
([Rust library](rust.md#add-the-crate)). A crate on crates.io may only depend on crates there,
so publishing `pdfblaze` would mean publishing the seven internal crates it is built from as well,
which are not API and change in any release. Publishing may come later if there is demand.

So that a minor release can add a variant or a field, the enums of `pdfblaze` and its structs with
public fields that may grow are `#[non_exhaustive]`: a `match` over such an enum needs a `_` arm,
and structs such as `Attachment` and `Date` are made with their constructors
(`Attachment::new`, `Date::new`), not with struct literals. `Severity` is the exception: its
three values stay within a major release. The list is in [Rust library](rust.md#stability).

## What may change in any release

The output. pdfblaze prints as Chrome does, and every release gets closer:

- Layout, line and page breaks, and the page count may change, because pdfblaze follows Chrome or the
  specifications more closely or fixes a bug, also where a document relied on the bug.
- CSS that was ignored may take effect.
- The bytes of the PDF change between releases, even with a fixed creation date (`--created`). Within one
  release, the same document, fonts and date give the same bytes ([The PDF](pdf.md)).
- A document may get other diagnostics: fewer as pdfblaze learns CSS, more as it learns to check
  things. Strict mode (`--strict`) can fail after an update on a document that passed
  before.

If your tests compare PDFs byte by byte or as images, update the references with each release.

What does not change in a minor release: the documented defaults (A4, tagged PDF, the built-in
font, no system fonts, American English for form controls, images without loss), the PDF/A levels, PDF/UA and the
invoice profiles. What is safe never changes: no network access, no files outside the root, no
scripts.

## Deprecations

Before something is removed in a major release, a minor release deprecates it and names what to
use instead. It keeps working until the next major release. You notice it:

- in Rust, as a compiler warning from `#[deprecated]`;
- on the command line, as a warning on standard error; the exit code stays the same;
- in CSS, as a `css.deprecated` diagnostic.

The changelog lists deprecations under *Deprecated*. A major release comes with
[UPGRADING.md](https://github.com/sundarshahi/pdfblaze/blob/main/UPGRADING.md), which lists every
breaking change and what to do; its section for 1.0 already collects what changed since 0.1.0,
and its section *Next major* collects the breaking changes planned for the next major release as
soon as they are decided.

## Supported versions

| | Now | Raised |
|---|---|---|
| Rust | 1.97 or newer | In a minor release, to a Rust release at least three months old, listed in the changelog |
| Platforms | Linux (x64, arm64, glibc 2.17 or newer, musl), macOS (x64, arm64), Windows x64 | Dropped only in a major release |

Security fixes go into the latest minor release. When a new major release comes out, the last
minor release of the previous major gets security fixes for six more months, time to plan the
upgrade. Older minor releases get none: an update within a major needs no changes
([security policy](../SECURITY.md#supported-versions)).

## Updating

- Read the changelog of every version between yours and the new one.
- Update every copy of the binary, and the programs that speak its worker protocol, to the same
  release: a binary of another release may ignore newer options ([Deployment](deployment.md)).
- Run your templates with `pdfblaze render --strict` in CI to see new diagnostics.
