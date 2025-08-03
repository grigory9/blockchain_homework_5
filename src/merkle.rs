use std::collections::HashMap;

use keccak_hash::{keccak, H256};

struct MerkleTree {
    root: MerkleTreeNode,
    leaf_hashes: Vec<H256>,
    leaf_index: HashMap<H256, usize>,
}

impl MerkleTree {
    fn new_from(data: &[String]) -> Self {
        let leaf_hashes: Vec<H256> = data.iter().map(|s| keccak(s.as_bytes())).collect();

        let leaf_index: HashMap<H256, usize> = leaf_hashes
            .iter()
            .enumerate()
            .map(|(i, h)| (*h, i))
            .collect();

        let root = MerkleTreeNode::new(&leaf_hashes);

        MerkleTree {
            root,
            leaf_hashes,
            leaf_index,
        }
    }

    /* Упрощенная функция добавления данных.
    Ее сложность О(n) так как перестраивает полностью дерево.
    Для прода необходима реализация хотя бы с сложностью O(log n).
    Для этого необходима другая структура дерева.
    */
    fn add_data(&mut self, data: &str) {
        let new_hash = keccak(data.as_bytes());
        self.leaf_hashes.push(new_hash);

        self.leaf_index = self
            .leaf_hashes
            .iter()
            .enumerate()
            .map(|(i, h)| (*h, i))
            .collect();

        // Полностью перестраиваем дерево
        self.root = MerkleTreeNode::new(&self.leaf_hashes);
    }

    fn make_proof(&self, data: &str) -> Option<Vec<(H256, bool)>> {
        let leaf_hash = keccak(data.as_bytes());
        let index = *self.leaf_index.get(&leaf_hash)?;
        println!("leaf_hash proof = {:?}", leaf_hash);
        println!("idex proof = {:?}", index);
        Some(self.root.make_proof_index(index, self.leaf_hashes.len()))
    }

    fn verify_proof(data: &str, proof: &[(H256, bool)], root_hash: &H256) -> bool {
        let mut current_hash = keccak(data.as_bytes());

        for (sibling_hash, is_left) in proof {
            if *is_left {
                current_hash = MerkleTreeNode::hash_pair(*sibling_hash, current_hash);
            } else {
                current_hash = MerkleTreeNode::hash_pair(current_hash, *sibling_hash);
            }
        }

        current_hash == *root_hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MerkleTreeNode {
    Leaf(H256),
    Node(Box<MerkleTreeNode>, Box<MerkleTreeNode>, H256),
    Empty,
}

impl MerkleTreeNode {
    fn new(data: &[H256]) -> Self {
        match data.len() {
            0 => Self::Empty,
            1 => Self::Leaf(data[0]),
            _ => {
                let left_size = (data.len() + 1) / 2; // Корректное разделение для нечётных размеров
                let left = Self::new(&data[..left_size]);
                let right = Self::new(&data[left_size..]);

                let hash = Self::hash_pair(left.hash(), right.hash());
                Self::Node(Box::new(left), Box::new(right), hash)
            }
        }
    }

    fn make_proof_index(&self, index: usize, total_size: usize) -> Vec<(H256, bool)> {
        match self {
            Self::Leaf(_) => Vec::new(), // Базовый случай: достигли цели
            Self::Empty => Vec::new(),
            Self::Node(left, right, _) => {
                let left_size = (total_size + 1) / 2; // Округление вверх

                if index < left_size {
                    // Идём в левое поддерево
                    let mut proof = left.make_proof_index(index, left_size);
                    // Добавляем соседа (правое поддерево) в КОНЕЦ
                    proof.push((right.hash(), false));
                    proof
                } else {
                    // Идём в правое поддерево
                    let mut proof =
                        right.make_proof_index(index - left_size, total_size - left_size);
                    // Добавляем соседа (левое поддерево) в КОНЕЦ
                    proof.push((left.hash(), true));
                    proof
                }
            }
        }
    }

    fn hash(&self) -> H256 {
        match self {
            Self::Leaf(hash) => *hash,
            Self::Node(_, _, hash) => *hash,
            Self::Empty => H256::zero(),
        }
    }

    // Вспомогательная функция для хэширования пары
    fn hash_pair(left: H256, right: H256) -> H256 {
        let mut concatenated = Vec::with_capacity(64);
        concatenated.extend_from_slice(left.as_bytes());
        concatenated.extend_from_slice(right.as_bytes());
        keccak(&concatenated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merkle_tree_add() {
        let data = vec!["Hello", "World", "!", "How", "are"]
            .iter()
            .map(|&s| s.to_string())
            .collect::<Vec<String>>();
        let mut tree = MerkleTree::new_from(&data);

        let data_to_add = vec!["you", "?", "I", "am", "fine", "thanks"]
            .iter()
            .map(|&s| s.to_string())
            .collect::<Vec<String>>();

        for elem in data_to_add {
            tree.add_data(&elem);
        }

        let proof = tree.make_proof("you").unwrap();

        assert!(MerkleTree::verify_proof("you", &proof, &tree.root.hash()));
    }
}
