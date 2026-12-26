# Argos changes to clap_derive 4.6.7

This copy of `clap_derive` 4.6.7 (MIT OR Apache-2.0, see the license files here) is used
through `[patch.crates-io]` in the root `Cargo.toml`.

## What changed

Only the generated code changed. The generated `from_arg_matches`, `augment_args` and
`augment_subcommands` (the parsing and the help) are byte-for-byte the same as in 4.6.7.

- `update_from_arg_matches_mut` (derive for structs and enums) is now
  `*self = from_arg_matches_mut(matches)?`. It used to update only the fields given on the
  command line.
- `augment_args_for_update`, `augment_subcommands_for_update` and `command_for_update` now
  call the normal `augment_args`, `augment_subcommands` and `command` instead of building
  a second, parallel command tree.
- The helpers that only the update code used were removed: `gen_updater`, the update
  branch of `gen_parsers`, and `gen_update_from_arg_matches`.

## Why

Argos never calls `update_from`, `try_update_from` or `command_for_update` (grep the
workspace). The unused update code was 41 % of the machine code of `argos-ops`, the crate
that holds almost all of the clap derives, and it made that crate slow to compile.

## Consequence

`update_from` and `try_update_from` do not keep the old values any more. They replace the
whole value, and required arguments are asked for again. Do not use them in Argos
without first restoring the update code.

## Updating to a newer clap

Copy `clap_derive` from the new version into this folder, then apply the four changes
above again (`src/derives/args.rs`, `src/derives/subcommand.rs`, `src/derives/into_app.rs`).
Check the change against the help and error output of `argos` before you merge.
