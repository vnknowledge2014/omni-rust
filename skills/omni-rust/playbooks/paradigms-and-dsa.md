# Paradigms, Cache-Aware DSA & Metaprogramming Ladder

Reference playbook for `omni-rust-architect` topics `oop-to-rust`, `fp-to-rust`, `dod-hardware`, `cache-aware-dsa`, `metaprogramming-ladder`, and `four-ring-workspace`.

## 1. OOP & FP Translation Rules

| Source Pattern | Idiomatic Rust Replacement | Why |
| --- | --- | --- |
| Closed class hierarchy, many operations | `enum` + exhaustive `match` | Compiler rejects unhandled variants |
| Open plugin interface, fixed operations | Small cohesive `trait` | Static dispatch by default; `dyn` only at cold boundaries |
| Cyclic parent/child pointers, `Rc<RefCell<T>>` | `Vec<Node>` / `SlotMap` + typed `u32` index | Eliminates borrow cycles and cache misses |
| Exceptions / null sentinel returns | `Result<T, E>` / `Option<T>` + `TryFrom` newtypes | Parse-Don't-Validate at Ring 3 entry |
| Deep recursive `Box<Expr>` on hot paths | Iterative worklist + flat arena buffer | Bounded stack usage and spatial locality |

## 2. Cache-Aware DSA Defaults

- **Sequences & queues**: `Vec<T>` / `VecDeque<T>` instead of `std::collections::LinkedList<T>` (`OR002`).
- **Concurrency queues**: Bounded `tokio::sync::mpsc::channel(cap)`, `std::sync::mpsc::sync_channel(cap)`, or `crossbeam_channel::bounded(cap)` instead of unbounded constructors (`OR003`).
- **Hot-loop records**: Struct-of-Arrays (SoA) or alignment-packed structs sorted largest-to-smallest (`OR010`).
- **Enum payloads**: `Box<LargePayload>` rare bulky variants alongside small unit variants (`OR010`).
- **Zero-alloc reads**: `&[u8]`, `&str`, `Cow<'a, str>` instead of repeated `.clone()` (`OR004`).

## 3. Metaprogramming Ladder (Bottom-Up Only)

1. Plain functions, enums, and generic traits.
2. Declarative `macro_rules!` for repetitive token plumbing.
3. `build.rs` deterministic codegen for external schemas.
4. Minimal derive proc-macro strictly as last resort when syntax inspection cannot be done declaratively.

## 4. 4-Ring Hexagonal Workspace Layering

- **Ring 0 (`*-core`)**: Pure domain types, invariants, deterministic state transitions. Zero ambient I/O (`OR007`), zero `tokio`/`reqwest`/`axum`/`tonic`/`*-adapter` deps (`OR009`).
- **Ring 1 (`*-ports`)**: `ClockPort`, `FsPort`, `ProcessPort`, `RngPort` trait contracts.
- **Ring 2 (engines / routers / linters / DST)**: Pure orchestration, `#![forbid(unsafe_code)]` (`OR005`).
- **Ring 3 (`*-adapter` / `*-cli`)**: Concrete runtime wiring, bounded channels, and isolated quarantine crates for any unavoidable `unsafe`.
