use crate::{block::Block, block::SerializableH256, blockchain_storage::BlockchainStorage};
use keccak_hash::H256;

#[derive(Debug, Default)]
pub struct Blockchain {
    storage: BlockchainStorage,
    pub block_creation_time: u64, // Время создания блока в секундах
    pub block_size: usize, // Транзакций в блоке. Если транзакций больше числа то время создания блока увеличивается на 1 секунду и наоборот уменьшается на 1 секунду
}

impl Blockchain {
    /// Создает новый блокчейн с настройками по умолчанию
    pub fn new() -> Self {
        println!("🔗 Инициализация блокчейна...");
        let storage = BlockchainStorage::new();
        let stats = storage.get_statistics();

        println!("📊 Загружено блоков из БД: {}", stats.total_blocks);

        Blockchain {
            storage,
            block_creation_time: 5, // 5 секунд по умолчанию
            block_size: 10,         // 10 транзакций на блок
        }
    }

    /// Создает новый блокчейн с указанным путем к базе данных
    pub fn new_with_path<P: AsRef<std::path::Path>>(path: P) -> Self {
        println!("🔗 Инициализация блокчейна с путем к БД...");
        let storage = BlockchainStorage::new_with_path(path);
        let stats = storage.get_statistics();

        println!("📊 Загружено блоков из БД: {}", stats.total_blocks);

        Blockchain {
            storage,
            block_creation_time: 5,
            block_size: 10,
        }
    }

    /// Завершает блок и добавляет его в хранилище LevelDB
    /// Вызывается узлом после валидации транзакций
    pub fn finalize_block(&mut self, block: Block) {
        let tx_count = block.transactions.len();

        // Адаптивная логика времени создания блока
        if tx_count > self.block_size {
            self.block_creation_time += 1;
            println!(
                "⏰ Время блока увеличено до {}с (транзакций: {})",
                self.block_creation_time, tx_count
            );
        } else if tx_count < self.block_size && self.block_creation_time > 1 {
            self.block_creation_time -= 1;
            println!(
                "⏰ Время блока уменьшено до {}с (транзакций: {})",
                self.block_creation_time, tx_count
            );
        }

        // Сохраняем блок в LevelDB
        self.storage.add_block(block);
    }

    /// Возвращает ссылку на хранилище блокчейна
    pub fn get_storage(&self) -> &BlockchainStorage {
        &self.storage
    }

    /// Возвращает количество блоков в блокчейне
    pub fn get_block_count(&self) -> usize {
        self.storage.len()
    }

    /// Получает блок по его хешу из LevelDB
    pub fn get_block_by_hash(&self, hash: &H256) -> Option<Block> {
        let serializable_hash = SerializableH256::from(*hash);
        self.storage.get_block(&serializable_hash)
    }

    /// Возвращает список всех хешей блоков
    pub fn get_all_block_hashes(&self) -> Vec<H256> {
        self.storage.block_hashes.iter().map(|h| h.0).collect()
    }

    /// Получает хеш последнего блока в цепи
    pub fn get_last_block_hash(&self) -> Option<H256> {
        self.storage.block_hashes.last().map(|h| h.0)
    }

    /// Возвращает текущее время создания блока
    pub fn get_block_creation_time(&self) -> u64 {
        self.block_creation_time
    }

    /// Возвращает целевой размер блока
    pub fn get_block_size(&self) -> usize {
        self.block_size
    }

    /// Получает все блоки из хранилища
    pub fn get_all_blocks(&self) -> Vec<Block> {
        self.storage.get_all_blocks()
    }

    /// Получает последний блок в цепи
    pub fn get_last_block(&self) -> Option<Block> {
        self.storage.get_last_block()
    }

    /// Получает блок по его высоте (позиции в цепи)
    pub fn get_block_by_height(&self, height: usize) -> Option<Block> {
        self.storage.get_block_by_height(height)
    }

    /// Проверяет существование блока в хранилище
    pub fn contains_block(&self, hash: &H256) -> bool {
        let serializable_hash = SerializableH256::from(*hash);
        self.storage.contains_block(&serializable_hash)
    }

    /// Возвращает статистику хранилища
    pub fn get_storage_statistics(&self) -> crate::blockchain_storage::StorageStatistics {
        self.storage.get_statistics()
    }
}
