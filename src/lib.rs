//! A Rust port of the [`ancestry`](https://github.com/stefankroes/ancestry) gem.
//!
//! [`Tree`] is an in-memory tree that answers the gem's navigation questions:
//! parent, root, ancestors, path, children, descendants, subtree, siblings and
//! depth. [`encode_path`] and [`decode_path`] read and write the preferred
//! `materialized_path2` format, `/1/2/`.

use std::collections::BTreeMap;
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

/// A tree stored as parent links, keyed by node id.
///
/// Children and roots are returned in key order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree<K> {
    parents: BTreeMap<K, Option<K>>,
}

impl<K> Default for Tree<K> {
    fn default() -> Self {
        Self {
            parents: BTreeMap::new(),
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
        let _ = self.parents.insert(id, Some(parent.clone()));
        Ok(())
    }

    /// Returns the parent id, or `None` for a root or a missing node.
    pub fn parent(&self, id: &K) -> Option<&K> {
        self.parents.get(id).and_then(|parent| parent.as_ref())
    }

    /// Returns the root nodes in key order.
    pub fn roots(&self) -> Vec<&K> {
        self.parents
            .iter()
            .filter(|(_, parent)| parent.is_none())
            .map(|(id, _)| id)
            .collect()
    }

    /// Returns the direct children of a node in key order.
    pub fn children(&self, id: &K) -> Vec<&K> {
        self.parents
            .iter()
            .filter(|(_, parent)| parent.as_ref() == Some(id))
            .map(|(child, _)| child)
            .collect()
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
        self.path(id).into_iter().next()
    }

    /// Returns the number of ancestors, or `None` for a missing node.
    pub fn depth(&self, id: &K) -> Option<usize> {
        let (key, _) = self.parents.get_key_value(id)?;
        Some(self.ancestors(key).len())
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
        for child in self.children(id) {
            result.push(child);
            self.collect_descendants(child, result);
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
        if !self.contains(id) {
            return Vec::new();
        }
        let parent = self.parent(id).cloned();
        let mut result = Vec::new();
        for (other, other_parent) in &self.parents {
            if other != id && other_parent == &parent {
                result.push(other);
            }
        }
        result
    }

    /// Returns true when the node exists and has no children.
    pub fn is_leaf(&self, id: &K) -> bool {
        self.contains(id) && self.children(id).is_empty()
    }

    /// Returns true when `ancestor` is above `node`.
    ///
    /// A node is not its own ancestor.
    pub fn is_ancestor_of(&self, ancestor: &K, node: &K) -> bool {
        self.ancestors(node).iter().any(|id| *id == ancestor)
    }

    /// Moves a node under a new parent, or makes it a root for `None`.
    pub fn reparent(&mut self, id: &K, new_parent: Option<&K>) -> Result<(), TreeError> {
        if !self.contains(id) {
            return Err(TreeError::NotFound);
        }
        let new_parent = new_parent.cloned();
        if let Some(parent) = new_parent.as_ref() {
            if !self.contains(parent) {
                return Err(TreeError::UnknownParent);
            }
            if parent == id || self.is_ancestor_of(id, parent) {
                return Err(TreeError::Cycle);
            }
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
        match strategy {
            OrphanStrategy::Restrict => {
                if !self.children(id).is_empty() {
                    return Err(TreeError::HasChildren);
                }
                let _ = self.parents.remove(id);
                Ok(vec![id.clone()])
            }
            OrphanStrategy::Rootify => {
                let children: Vec<K> = self.children(id).into_iter().cloned().collect();
                for child in children {
                    let _ = self.parents.insert(child, None);
                }
                let _ = self.parents.remove(id);
                Ok(vec![id.clone()])
            }
            OrphanStrategy::Destroy => {
                let ids: Vec<K> = self.subtree(id).into_iter().cloned().collect();
                for node in &ids {
                    let _ = self.parents.remove(node);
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
