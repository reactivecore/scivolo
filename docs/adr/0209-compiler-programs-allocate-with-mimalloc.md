# ADR 0209 — The compiler programs allocate with mimalloc

Status: accepted · Date: 2026-12-27

## Context
The compiler allocates many small, short-lived blocks: malloc and free take 11.5 % of a run of
`scivolo-jvm` on the Scala 3 compiler (#1363).

## Decision
- `scivolo-jvm`, `scivolo-lower` and `scivolo-js` set mimalloc as Rust's global allocator, each in
  its `main.rs`. The library crates set none, so tests, `scivolo`, `scivolo-aot`, the programs it
  links and the browser's module keep the system's.
- mimalloc does not replace C's `malloc`: the macro VM's collector, the C runtime and what macros
  call through `dlsym` keep it, and the VM's permanent heap asks the system's allocator. A block
  is freed by the side that allocated it.

## Alternatives
- Replacing `malloc` in the whole process (mimalloc's `override`): changes the memory of the C
  runtime and of libraries loaded later, for no gain in the compiler.
- jemalloc: a larger C build with its own configure step, and a page size fixed at build time.
- Only fewer allocations in the compiler: work per call site; both can be done.

## Consequences
- The three programs need a C compiler to build, as `crates/snrt` already does.
- mimalloc's licence (MIT) is shipped as `licenses/mimalloc.txt`: the crate's own licence file does
  not name its authors.
- Rust code must not pass a `Box`, `Vec` or `CString` to C to free, nor free a C block itself.
