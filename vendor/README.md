# Vendored crates

## hayro-syntax

[hayro-syntax](https://github.com/LaurenzV/hayro) 0.7.2, MIT OR Apache-2.0 (its `LICENSE-MIT` and
`LICENSE-APACHE` are in its folder), with one change backported from 0.8.0: arrays and
dictionaries may nest at most 64 levels deep in one object (`MAX_OBJECT_NESTING_DEPTH` in
`src/object/mod.rs`, used by the `skip_with_depth` methods). 0.7.2 skipped nested objects
recursively with no limit, so a 10 KB PDF with a deeply nested array in a compressed object
stream overflowed the stack and aborted the process.

krilla pins hayro-syntax 0.7, so the workspace's `[patch.crates-io]` puts this copy in its place.
Remove it, and the patch, once krilla moves to 0.8 or newer.

Nothing else differs from the published 0.7.2: compare with
`diff -r vendor/hayro-syntax ~/.cargo/registry/src/*/hayro-syntax-0.7.2`.
