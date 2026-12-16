//! A Rust port of the [`ancestry`](https://github.com/stefankroes/ancestry) gem.
//!
//! [`Tree`] is an in-memory tree that answers the gem's navigation questions:
//! parent, root, ancestors, path, children, descendants, subtree, siblings and
//! depth. [`encode_path`] and [`decode_path`] read and write the preferred
//! `materialized_path2` format, `/1/2/`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// What happens to the children of a removed node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrphanStrategy {
    /// Remove the node and all of its descendants. This is the gem default.
    Destroy,
    /// Remove the node and make each direct child a root.
    Rootify,
    /// Remove the node only when it has no children.
    Restrict,
}

/// A tree error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeError {
    /// The node id already exists.
    DuplicateId,
    /// The parent id does not exist.
    UnknownParent,
    /// The node id does not exist.
    NotFound,
    /// A node cannot become a child of its own descendant.
    Cycle,
    /// A non-leaf node cannot be removed with [`OrphanStrategy::Restrict`].
    HasChildren,
    /// The materialized path text is not valid.
    InvalidPath,
}

impl fmt::Display for TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::DuplicateId => "node id already exists",
            Self::UnknownParent => "parent id does not exist",
            Self::NotFound => "node id does not exist",
            Self::Cycle => "a node cannot be its own ancestor",
            Self::HasChildren => "node has children",
            Self::InvalidPath => "invalid materialized path",
        };
        f.write_str(text)
    }
}

impl std::error::Error for TreeError {}

/// A tree stored as parent links plus child and root indexes, keyed by node id.
///
/// Children and roots are returned in key order. Navigation reads the child
/// index instead of scanning every node, and descendant walks are iterative.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree<K> {
    parents: BTreeMap<K, Option<K>>,
    children: BTreeMap<K, BTreeSet<K>>,
    roots: BTreeSet<K>,
}

impl<K> Default for Tree<K> {
    fn default() -> Self {
        Self {
            parents: BTreeMap::new(),
            children: BTreeMap::new(),
            roots: BTreeSet::new(),
        }
    }
}

impl<K> Tree<K> {
    /// Creates an empty tree.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of nodes.
    pub fn len(&self) -> usize {
        self.parents.len()
    }

    /// Returns true when the tree has no nodes.
    pub fn is_empty(&self) -> bool {
        self.parents.is_empty()
    }
}

impl<K> Tree<K>
where
    K: Clone + Ord,
{
    /// Returns true when the node id exists.
    pub fn contains(&self, id: &K) -> bool {
        self.parents.contains_key(id)
    }

    /// Adds a root node.
    pub fn add_root(&mut self, id: K) -> Result<(), TreeError> {
        if self.parents.contains_key(&id) {
            return Err(TreeError::DuplicateId);
        }
        let _ = self.roots.insert(id.clone());
        let _ = self.parents.insert(id, None);
        Ok(())
    }

    /// Adds a node below an existing parent.
    pub fn add_child(&mut self, id: K, parent: &K) -> Result<(), TreeError> {
        if self.parents.contains_key(&id) {
            return Err(TreeError::DuplicateId);
        }
        if !self.parents.contains_key(parent) {
            return Err(TreeError::UnknownParent);
        }
        let _ = self.parents.insert(id.clone(), Some(parent.clone()));
        let _ = self.children.entry(parent.clone()).or_default().insert(id);
        Ok(())
    }

    /// Returns the parent id, or `None` for a root or a missing node.
    pub fn parent(&self, id: &K) -> Option<&K> {
        self.parents.get(id).and_then(|parent| parent.as_ref())
    }

    /// Returns the root nodes in key order.
    pub fn roots(&self) -> Vec<&K> {
        self.roots.iter().collect()
    }

    /// Returns the direct children of a node in key order.
    pub fn children(&self, id: &K) -> Vec<&K> {
        match self.children.get(id) {
            Some(children) => children.iter().collect(),
            None => Vec::new(),
        }
    }

    /// Returns the ancestors of a node from the root down to the parent.
    pub fn ancestors(&self, id: &K) -> Vec<&K> {
        let mut result = Vec::new();
        let mut current = self.parent(id);
        while let Some(parent) = current {
            result.push(parent);
            current = self.parent(parent);
        }
        result.reverse();
        result
    }

    /// Returns the path from the root to the node, including the node.
    ///
    /// A missing node returns an empty vector.
    pub fn path(&self, id: &K) -> Vec<&K> {
        let Some((key, _)) = self.parents.get_key_value(id) else {
            return Vec::new();
        };
        let mut result = self.ancestors(key);
        result.push(key);
        result
    }

    /// Returns the root of a node, or `None` for a missing node.
    pub fn root(&self, id: &K) -> Option<&K> {
        let mut current = self.parents.get_key_value(id)?.0;
        while let Some(parent) = self.parent(current) {
            current = parent;
        }
        Some(current)
    }

    /// Returns the number of ancestors, or `None` for a missing node.
    pub fn depth(&self, id: &K) -> Option<usize> {
        let mut current = self.parents.get_key_value(id)?.0;
        let mut depth = 0;
        while let Some(parent) = self.parent(current) {
            depth += 1;
            current = parent;
        }
        Some(depth)
    }

    /// Returns every descendant of a node in depth-first order.
    pub fn descendants(&self, id: &K) -> Vec<&K> {
        let mut result = Vec::new();
        if let Some((key, _)) = self.parents.get_key_value(id) {
            self.collect_descendants(key, &mut result);
        }
        result
    }

    fn collect_descendants<'a>(&'a self, id: &K, result: &mut Vec<&'a K>) {
        let mut stack: Vec<&'a K> = match self.children.get(id) {
            Some(children) => children.iter().rev().collect(),
            None => return,
        };
        while let Some(node) = stack.pop() {
            result.push(node);
            if let Some(children) = self.children.get(node) {
                stack.extend(children.iter().rev());
            }
        }
    }

    /// Returns the node and all of its descendants in depth-first order.
    ///
    /// A missing node returns an empty vector.
    pub fn subtree(&self, id: &K) -> Vec<&K> {
        let Some((key, _)) = self.parents.get_key_value(id) else {
            return Vec::new();
        };
        let mut result = vec![key];
        self.collect_descendants(key, &mut result);
        result
    }

    /// Returns the other nodes that share the parent of `id`.
    pub fn siblings(&self, id: &K) -> Vec<&K> {
        let Some((key, parent)) = self.parents.get_key_value(id) else {
            return Vec::new();
        };
        match parent {
            Some(parent) => match self.children.get(parent) {
                Some(children) => children.iter().filter(|other| *other != key).collect(),
                None => Vec::new(),
            },
            None => self.roots.iter().filter(|other| *other != key).collect(),
        }
    }

    /// Returns true when the node exists and has no children.
    pub fn is_leaf(&self, id: &K) -> bool {
        self.contains(id)
            && self
                .children
                .get(id)
                .is_none_or(|children| children.is_empty())
    }

    /// Returns true when `ancestor` is above `node`.
    ///
    /// A node is not its own ancestor.
    pub fn is_ancestor_of(&self, ancestor: &K, node: &K) -> bool {
        let mut current = self.parent(node);
        while let Some(parent) = current {
            if parent == ancestor {
                return true;
            }
            current = self.parent(parent);
        }
        false
    }

    /// Moves a node under a new parent, or makes it a root for `None`.
    pub fn reparent(&mut self, id: &K, new_parent: Option<&K>) -> Result<(), TreeError> {
        if !self.contains(id) {
            return Err(TreeError::NotFound);
        }
        if let Some(parent) = new_parent {
            if !self.contains(parent) {
                return Err(TreeError::UnknownParent);
            }
            if parent == id || self.is_ancestor_of(id, parent) {
                return Err(TreeError::Cycle);
            }
        }
        let old_parent = self.parents.get(id).cloned().flatten();
        let new_parent = new_parent.cloned();
        if old_parent == new_parent {
            return Ok(());
        }
        if let Some(old_parent) = old_parent {
            if let Some(children) = self.children.get_mut(&old_parent) {
                let _ = children.remove(id);
            }
        } else {
            let _ = self.roots.remove(id);
        }
        if let Some(parent) = new_parent.as_ref() {
            let _ = self
                .children
                .entry(parent.clone())
                .or_default()
                .insert(id.clone());
        } else {
            let _ = self.roots.insert(id.clone());
        }
        let _ = self.parents.insert(id.clone(), new_parent);
        Ok(())
    }

    /// Removes a node with an orphan strategy and returns the removed ids.
    ///
    /// [`OrphanStrategy::Destroy`] returns the whole subtree in depth-first
    /// order. The other strategies return only the removed node. On error the
    /// tree is unchanged.
    pub fn remove(&mut self, id: &K, strategy: OrphanStrategy) -> Result<Vec<K>, TreeError> {
        if !self.contains(id) {
            return Err(TreeError::NotFound);
        }
        if strategy == OrphanStrategy::Restrict
            && self
                .children
                .get(id)
                .is_some_and(|children| !children.is_empty())
        {
            return Err(TreeError::HasChildren);
        }
        let parent = self.parents.get(id).cloned().flatten();
        match strategy {
            OrphanStrategy::Restrict => {
                if let Some(parent) = parent {
                    if let Some(children) = self.children.get_mut(&parent) {
                        let _ = children.remove(id);
                    }
                } else {
                    let _ = self.roots.remove(id);
                }
                let _ = self.parents.remove(id);
                let _ = self.children.remove(id);
                Ok(vec![id.clone()])
            }
            OrphanStrategy::Rootify => {
                if let Some(parent) = parent {
                    if let Some(children) = self.children.get_mut(&parent) {
                        let _ = children.remove(id);
                    }
                } else {
                    let _ = self.roots.remove(id);
                }
                let direct = self.children.remove(id).unwrap_or_default();
                for child in direct {
                    let _ = self.roots.insert(child.clone());
                    let _ = self.parents.insert(child, None);
                }
                let _ = self.parents.remove(id);
                Ok(vec![id.clone()])
            }
            OrphanStrategy::Destroy => {
                let ids: Vec<K> = self.subtree(id).into_iter().cloned().collect();
                if let Some(parent) = parent {
                    if let Some(children) = self.children.get_mut(&parent) {
                        let _ = children.remove(id);
                    }
                } else {
                    let _ = self.roots.remove(id);
                }
                for node in &ids {
                    let _ = self.parents.remove(node);
                    let _ = self.children.remove(node);
                    let _ = self.roots.remove(node);
                }
                Ok(ids)
            }
        }
    }
}

/// Encodes ancestor ids in the preferred `materialized_path2` form.
///
/// A root node has no ancestors and encodes as `/`. A child of node 2 under
/// root 1 has ancestors `[1, 2]` and encodes as `/1/2/`.
pub fn encode_path(ancestor_ids: &[u64]) -> String {
    let mut result = String::from("/");
    for id in ancestor_ids {
        result.push_str(&id.to_string());
        result.push('/');
    }
    result
}

/// Decodes the preferred `materialized_path2` form into ancestor ids.
///
/// Both `/` and an empty string decode as no ancestors.
pub fn decode_path(path: &str) -> Result<Vec<u64>, TreeError> {
    if path.is_empty() || path == "/" {
        return Ok(Vec::new());
    }
    let inner = path.strip_prefix('/').ok_or(TreeError::InvalidPath)?;
    let inner = inner.strip_suffix('/').ok_or(TreeError::InvalidPath)?;
    let mut ids = Vec::new();
    for part in inner.split('/') {
        if part.is_empty() {
            return Err(TreeError::InvalidPath);
        }
        let id = part.parse::<u64>().map_err(|_| TreeError::InvalidPath)?;
        ids.push(id);
    }
    Ok(ids)
}
