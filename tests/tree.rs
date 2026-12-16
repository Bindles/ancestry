use ancestry::{decode_path, encode_path, OrphanStrategy, Tree, TreeError};

fn sample() -> Tree<u64> {
    let mut tree = Tree::new();
    tree.add_root(1).expect("root 1");
    tree.add_root(5).expect("root 5");
    tree.add_child(2, &1).expect("child 2");
    tree.add_child(3, &2).expect("child 3");
    tree.add_child(4, &1).expect("child 4");
    tree
}

#[test]
fn navigation_matches_the_materialized_path_shape() {
    let tree = sample();
    assert_eq!(tree.len(), 5);
    assert!(!tree.is_empty());
    assert_eq!(tree.roots(), vec![&1, &5]);
    assert_eq!(tree.parent(&3), Some(&2));
    assert_eq!(tree.parent(&1), None);
    assert_eq!(tree.parent(&99), None);
    assert_eq!(tree.children(&1), vec![&2, &4]);
    assert_eq!(tree.children(&3), Vec::<&u64>::new());
    assert_eq!(tree.ancestors(&3), vec![&1, &2]);
    assert_eq!(tree.path(&3), vec![&1, &2, &3]);
    assert!(tree.path(&99).is_empty());
    assert_eq!(tree.root(&3), Some(&1));
    assert_eq!(tree.root(&5), Some(&5));
    assert_eq!(tree.depth(&3), Some(2));
    assert_eq!(tree.depth(&5), Some(0));
    assert_eq!(tree.depth(&99), None);
    assert_eq!(tree.descendants(&1), vec![&2, &3, &4]);
    assert_eq!(tree.subtree(&1), vec![&1, &2, &3, &4]);
    assert!(tree.subtree(&99).is_empty());
    assert_eq!(tree.siblings(&2), vec![&4]);
    assert_eq!(tree.siblings(&1), vec![&5]);
    assert!(tree.siblings(&3).is_empty());
    assert!(tree.siblings(&99).is_empty());
    assert!(tree.is_leaf(&3));
    assert!(!tree.is_leaf(&2));
    assert!(!tree.is_leaf(&99));
    assert!(tree.is_ancestor_of(&1, &3));
    assert!(!tree.is_ancestor_of(&3, &1));
    assert!(!tree.is_ancestor_of(&3, &3));
    assert!(tree.contains(&4));
    assert!(!tree.contains(&99));
}

#[test]
fn add_and_reparent_validate_ids_and_cycles() {
    let mut tree = sample();
    assert_eq!(tree.add_root(1), Err(TreeError::DuplicateId));
    assert_eq!(tree.add_child(2, &1), Err(TreeError::DuplicateId));
    assert_eq!(tree.add_child(6, &99), Err(TreeError::UnknownParent));
    assert!(tree.add_child(6, &3).is_ok());
    assert_eq!(tree.depth(&6), Some(3));
    assert_eq!(tree.reparent(&4, Some(&3)), Ok(()));
    assert_eq!(tree.path(&4), vec![&1, &2, &3, &4]);
    assert_eq!(tree.siblings(&4), vec![&6]);
    assert_eq!(tree.reparent(&1, Some(&4)), Err(TreeError::Cycle));
    assert_eq!(tree.reparent(&1, Some(&1)), Err(TreeError::Cycle));
    assert_eq!(tree.reparent(&99, Some(&1)), Err(TreeError::NotFound));
    assert_eq!(tree.reparent(&6, Some(&99)), Err(TreeError::UnknownParent));
    assert_eq!(tree.reparent(&1, None), Ok(()));
    assert_eq!(tree.parent(&1), None);
    assert_eq!(tree.reparent(&99, None), Err(TreeError::NotFound));
}

#[test]
fn orphan_strategies_change_or_keep_the_tree() {
    let mut restricted = sample();
    assert_eq!(
        restricted.remove(&2, OrphanStrategy::Restrict),
        Err(TreeError::HasChildren)
    );
    assert_eq!(restricted.len(), 5);
    assert_eq!(restricted.remove(&3, OrphanStrategy::Restrict), Ok(vec![3]));
    assert_eq!(restricted.children(&2), Vec::<&u64>::new());
    assert_eq!(
        restricted.remove(&3, OrphanStrategy::Restrict),
        Err(TreeError::NotFound)
    );

    let mut rootified = sample();
    assert_eq!(rootified.remove(&2, OrphanStrategy::Rootify), Ok(vec![2]));
    assert_eq!(rootified.parent(&3), None);
    assert_eq!(rootified.roots(), vec![&1, &3, &5]);
    assert_eq!(rootified.depth(&3), Some(0));

    let mut destroyed = sample();
    assert_eq!(
        destroyed.remove(&1, OrphanStrategy::Destroy),
        Ok(vec![1, 2, 3, 4])
    );
    assert_eq!(destroyed.len(), 1);
    assert_eq!(destroyed.roots(), vec![&5]);
    assert_eq!(
        destroyed.remove(&1, OrphanStrategy::Destroy),
        Err(TreeError::NotFound)
    );
}

#[test]
fn indexed_moves_and_deep_walks_stay_consistent() {
    let mut tree = Tree::new();
    tree.add_root(0).expect("root");
    for id in 1..=2_000_u64 {
        tree.add_child(id, &(id - 1)).expect("child");
    }
    assert_eq!(tree.depth(&2_000), Some(2_000));
    assert_eq!(tree.root(&2_000), Some(&0));
    assert_eq!(tree.descendants(&0).len(), 2_000);
    assert_eq!(tree.subtree(&0).len(), 2_001);

    assert_eq!(tree.reparent(&2, Some(&1)), Ok(()));
    assert_eq!(tree.children(&1), vec![&2]);
    assert_eq!(tree.reparent(&2, None), Ok(()));
    assert_eq!(tree.children(&1), Vec::<&u64>::new());
    assert_eq!(tree.roots(), vec![&0, &2]);
    assert_eq!(tree.reparent(&2, Some(&0)), Ok(()));
    assert_eq!(tree.roots(), vec![&0]);

    let mut rootified = sample();
    assert_eq!(rootified.remove(&1, OrphanStrategy::Rootify), Ok(vec![1]));
    assert_eq!(rootified.roots(), vec![&2, &4, &5]);
    assert_eq!(rootified.children(&2), vec![&3]);
    assert_eq!(rootified.siblings(&2), vec![&4, &5]);

    let removed = tree.remove(&0, OrphanStrategy::Destroy).expect("destroy");
    assert_eq!(removed.len(), 2_001);
    assert!(tree.is_empty());
    assert!(tree.roots().is_empty());
}

#[test]
fn materialized_paths_round_trip() {
    assert_eq!(encode_path(&[]), "/");
    assert_eq!(encode_path(&[1, 2]), "/1/2/");
    assert_eq!(decode_path(""), Ok(Vec::new()));
    assert_eq!(decode_path("/"), Ok(Vec::new()));
    assert_eq!(decode_path("/1/2/"), Ok(vec![1, 2]));
    assert_eq!(decode_path("1/2/"), Err(TreeError::InvalidPath));
    assert_eq!(decode_path("/1/2"), Err(TreeError::InvalidPath));
    assert_eq!(decode_path("/1//2/"), Err(TreeError::InvalidPath));
    assert_eq!(decode_path("//"), Err(TreeError::InvalidPath));
    assert_eq!(decode_path("/1/x/"), Err(TreeError::InvalidPath));
    let cases: [Vec<u64>; 3] = [vec![], vec![7], vec![1, 2, 3]];
    for ids in cases {
        let text = encode_path(&ids);
        assert_eq!(decode_path(&text), Ok(ids));
    }
}
