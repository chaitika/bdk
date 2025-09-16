use bdk_core::{CheckPoint};
use bdk_testenv::{block_id, hash};
use bitcoin::BlockHash;

/// Inserting a block that already exists in the checkpoint chain must always succeed.
#[test]
fn checkpoint_insert_existing() {
    let blocks = &[
        block_id!(0, "genesis"),
        block_id!(1, "A"),
        block_id!(2, "B"),
        block_id!(3, "C"),
    ];

    // Index `i` allows us to test with chains of different length.
    // Index `j` allows us to test inserting different block heights.
    for i in 0..blocks.len() {
        let cp_chain = CheckPoint::from_blocks(
            blocks[..=i]
                .iter()
                .copied()
                .map(|block_id| (block_id.height, block_id.hash)),
        )
        .expect("must construct valid chain");

        for j in 0..=i {
            let block_to_insert = cp_chain
                .get(j as u32)
                .expect("cp of height must exist")
                .block_id();
            let new_cp_chain = cp_chain
                .clone()
                .insert(block_to_insert.height, block_to_insert.hash);

            assert_eq!(
                new_cp_chain, cp_chain,
                "must not divert from original chain"
            );
            assert!(new_cp_chain.eq_ptr(&cp_chain), "pointers must still match");
        }
    }
}

#[test]
fn checkpoint_destruction_is_sound() {
    // Prior to the fix in https://github.com/bitcoindevkit/bdk/pull/1731
    // this could have caused a stack overflow due to drop recursion in Arc.
    // We test that a long linked list can clean itself up without blowing
    // out the stack.
    let mut cp = CheckPoint::new(0, hash!("g"));
    let end = 10_000;
    for height in 1u32..end {
        let hash: BlockHash = bitcoin::hashes::Hash::hash(height.to_be_bytes().as_slice());
        cp = cp.push(height, hash).unwrap();
    }
    assert_eq!(cp.iter().count() as u32, end);
}

/// Test the cumulative XOR functionality for checkpoint chains.
#[test]
fn checkpoint_cumulative_xor() {
    let genesis_hash = hash!("genesis");
    let block1_hash = hash!("block1");
    let block2_hash = hash!("block2");
    
    // Test 1: Single checkpoint (genesis)
    let genesis_cp = CheckPoint::new(0, genesis_hash);
    assert_eq!(genesis_cp.cumulative_hash_xor(), genesis_hash);
    
    // Test 2: Chain construction with push
    let chain1 = genesis_cp.clone()
        .push(1, block1_hash).unwrap()
        .push(2, block2_hash).unwrap();
    
    // Test 3: Different construction path for same blocks
    let chain2 = CheckPoint::from_blocks([
        (0, genesis_hash),
        (1, block1_hash), 
        (2, block2_hash)
    ]).unwrap();
    
    // Test 4: Same sparse chains should have same XOR
    assert_eq!(chain1.cumulative_hash_xor(), chain2.cumulative_hash_xor());
    
    // Test 5: Equality comparison should be fast now
    assert_eq!(chain1, chain2);
    
    // Test 6: Different chains should have different XOR
    let different_chain = CheckPoint::from_blocks([
        (0, genesis_hash),
        (1, block1_hash), 
        (2, hash!("different_block2"))
    ]).unwrap();
    
    assert_ne!(chain1.cumulative_hash_xor(), different_chain.cumulative_hash_xor());
    assert_ne!(chain1, different_chain);
    
}

/// Test XOR behavior during insert operations
#[test]
fn checkpoint_xor_during_insert() {
    let genesis_hash: BlockHash = hash!("genesis");
    let block5_hash: BlockHash = hash!("block5");
    let block10_hash: BlockHash = hash!("block10");
    let block7_hash: BlockHash = hash!("block7");

    
    // Create a sparse chain: genesis -> block5 -> block10
    let original_chain = CheckPoint::from_blocks([
        (0, genesis_hash),
        (5, block5_hash),
        (10, block10_hash)
    ]).unwrap();
    
    // Insert block7 in the middle
    let new_chain = original_chain.clone().insert(7, block7_hash);
    
        // The new chain should have all 4 blocks, verify by comparing with expected chain
    let expected_chain = CheckPoint::from_blocks([
        (0, genesis_hash),
        (5, block5_hash),
        (7, block7_hash),
        (10, block10_hash)
    ]).unwrap();
    
    assert_eq!(new_chain.cumulative_hash_xor(), expected_chain.cumulative_hash_xor());
    assert_eq!(new_chain, expected_chain);
    
    // Test conflict case - replace block10 with a different hash
    let conflict_hash: BlockHash = hash!("conflict_block10");
    let conflict_chain = original_chain.insert(10, conflict_hash);
    
    // Expected chain after conflict: genesis -> block5 -> conflict_block10
    // (original block10 is removed due to conflict)
    let expected_conflict_chain = CheckPoint::from_blocks([
        (0, genesis_hash),
        (5, block5_hash),
        (10, conflict_hash)
    ]).unwrap();
    
    assert_eq!(conflict_chain.cumulative_hash_xor(), expected_conflict_chain.cumulative_hash_xor());
    assert_eq!(conflict_chain, expected_conflict_chain);

}
