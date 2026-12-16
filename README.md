# ancestry

[![CI](https://github.com/Bindles/ancestry/actions/workflows/ci.yml/badge.svg)](https://github.com/Bindles/ancestry/actions/workflows/ci.yml)

Materialized-path ids and an in-memory tree with orphan strategies, for Rust.

A Rust port of the [`ancestry`](https://github.com/stefankroes/ancestry) gem.
Part of [#rustports](https://github.com/Bindles/bindles#rust-ports-rustports).

Online: [GitHub](https://github.com/Bindles/ancestry) ·
[Docs](https://bindles-rust-ports-7k5h3q.freebuff.site/docs/ancestry) ·
[How and why](https://bindles-rust-ports-7k5h3q.freebuff.site/blog/ancestry-how-and-why) ·
[Map](https://github.com/Bindles/bindles#rust-ports-rustports).

## Status

Version 0.1.0. One crate, no dependencies, tests on stable Rust.
The core is framework-neutral and enables `#![forbid(unsafe_code)]` and
`#![warn(missing_docs)]`.

## Rails to Rust

| ancestry gem | this crate |
| --- | --- |
| `has_ancestry` on a model with an `ancestry` column | `Tree<K>` with parent links |
| `ancestry` column, `materialized_path2` format | `encode_path`, `decode_path` |
| `parent`, `parent_id` | `parent` |
| `ancestors`, `ancestor_ids` | `ancestors`, `path` |
| `root`, `root_id` | `root` |
| `children`, `child_ids` | `children` |
| `descendants`, `subtree` | `descendants`, `subtree` |
| `siblings`, `siblings_of` | `siblings(&id)` (does not include the node) |
| `depth`, `is_root?`, `is_childless?` | `depth`, `depth(&id) == Some(0)`, `is_leaf` |
| `descendant_of?`, `ancestor_of?` | `is_ancestor_of(ancestor, node)` |
| `orphan_strategy: :destroy/:rootify/:restrict` | `OrphanStrategy` |
| `update` with a new parent | `reparent` (rejects cycles) |

## Quick start

```rust
use ancestry::{OrphanStrategy, Tree};

let mut tree = Tree::new();
tree.add_root(1).expect("root");
tree.add_child(2, &1).expect("child");
tree.add_child(3, &2).expect("grandchild");

assert_eq!(tree.path(&3), vec![&1, &2, &3]);
assert_eq!(tree.depth(&3), Some(2));
assert_eq!(tree.descendants(&1), vec![&2, &3]);
assert!(tree.is_ancestor_of(&1, &3));

let removed = tree.remove(&2, OrphanStrategy::Rootify).expect("remove");
assert_eq!(removed, vec![2]);
assert_eq!(tree.root(&3), Some(&3));
```

## Rules

- Node ids are unique. A duplicate id or an unknown parent is an error.
- `reparent` rejects a new parent that is the node itself or one of its
  descendants. A cycle never enters the tree.
- `children`, `roots` and `siblings` come back in key order. `descendants` and
  `subtree` use depth-first order.
- `OrphanStrategy::Destroy` removes the node and its whole subtree and returns
  the removed ids. `Rootify` removes only the node and makes its direct
  children roots. `Restrict` refuses when the node has children. A failed
  removal leaves the tree unchanged.
- `encode_path` and `decode_path` use the `materialized_path2` format. The root
  path is `/`; a child stores its ancestors as `/1/2/`.
- A missing id gives an empty vector or `None` from read methods.

## API

`Tree<K>` uses ordered maps and sets, so navigation reads the child index
instead of scanning every node; descendant walks are iterative and do not use
recursion.

| Method | Returns | Description |
| --- | --- | --- |
| `new`, `default` | `Tree<K>` | An empty tree. |
| `len`, `is_empty`, `contains` | `usize`, `bool`, `bool` | Size and node membership. |
| `add_root(id)` | `Result<(), TreeError>` | Add a root; duplicate ids fail. |
| `add_child(id, parent)` | `Result<(), TreeError>` | Add below an existing parent. |
| `parent`, `children`, `roots` | `Option<&K>`, `Vec<&K>`, `Vec<&K>` | Parent lookup and key-ordered children/roots. |
| `ancestors`, `path`, `root`, `depth` | `Vec<&K>`, `Vec<&K>`, `Option<&K>`, `Option<usize>` | Upward navigation. |
| `descendants`, `subtree` | `Vec<&K>` | Iterative depth-first order. |
| `siblings`, `is_leaf`, `is_ancestor_of` | `Vec<&K>`, `bool`, `bool` | Relative queries; `siblings` excludes the node itself. |
| `reparent(id, parent)` | `Result<(), TreeError>` | Move a node; rejects cycles and missing ids. |
| `remove(id, strategy)` | `Result<Vec<K>, TreeError>` | Remove with `Destroy`, `Rootify` or `Restrict`; errors leave the tree unchanged. |

`encode_path` and `decode_path` convert between `u64` ancestor lists and the
`materialized_path2` text format. `TreeError` implements `Display` and
`std::error::Error`.

## Limits

- The tree is in memory. There is no ActiveRecord model, scope, query builder,
  depth cache, counter cache or touch callback.
- `ancestry_format` alternatives (`:materialized_path`, `:materialized_path3`,
  `:ltree`, `:array`) and string or UUID primary keys are not ported.
  `encode_path` and `decode_path` take `u64` ids.
- `arrange`, `arrange_serializable`, `sort_by_ancestry` and the `:adopt` and
  `:none` orphan strategies are not ported.
- `siblings` excludes the reference node and returns a vector, not a scope.

## Tests

```sh
cargo test
```

CI runs `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`
and `cargo test --all-features` on every push.

## License

MIT.
