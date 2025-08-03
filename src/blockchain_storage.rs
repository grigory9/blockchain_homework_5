use crate::block::{Block, SerializableH256};
use leveldb::database::Database;
use leveldb::kv::KV;
use leveldb::options::{Options, ReadOptions, WriteOptions};
// use serde::{Deserialize, Serialize}; // Currently unused
use std::collections::HashMap;
use std::path::Path;

/// Структура для хранения блокчейна в LevelDB
impl std::fmt::Debug for BlockchainStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockchainStorage")
            .field("block_hashes", &self.block_hashes)
            .field("block_heights", &self.block_heights)
            .field("next_key", &self.next_key)
            .field("hash_to_key", &self.hash_to_key)
            .finish()
    }
}

pub struct BlockchainStorage {
    /// База данных LevelDB для постоянного хранения блоков
    db: Database<i32>,
    /// Кэш хешей блоков в порядке добавления (для быстрого доступа)
    pub block_hashes: Vec<SerializableH256>,
    /// Кэш высот блоков (хеш -> высота)
    pub block_heights: HashMap<SerializableH256, usize>,
    /// Счетчик для генерации уникальных ключей
    next_key: i32,
    /// Маппинг хешей блоков в i32 ключи
    hash_to_key: HashMap<SerializableH256, i32>,
}

/// Предопределенные ключи для метаданных
const BLOCK_HASHES_KEY: i32 = -1;
const BLOCK_HEIGHTS_KEY: i32 = -2;
const NEXT_KEY_COUNTER: i32 = -3;

impl Default for BlockchainStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockchainStorage {
    /// Создает новое хранилище блокчейна с LevelDB
    pub fn new() -> Self {
        Self::new_with_path("blockchain_data")
    }

    /// Создает новое хранилище блокчейна с указанным путем к БД
    pub fn new_with_path<P: AsRef<Path>>(path: P) -> Self {
        let mut options = Options::new();
        options.create_if_missing = true;

        let database = match Database::open(path.as_ref(), options) {
            Ok(db) => db,
            Err(e) => {
                eprintln!("Ошибка при открытии базы данных: {}", e);
                panic!("Не удалось открыть базу данных LevelDB");
            }
        };

        let mut storage = BlockchainStorage {
            db: database,
            block_hashes: Vec::new(),
            block_heights: HashMap::new(),
            next_key: 0,
            hash_to_key: HashMap::new(),
        };

        // Загружаем существующие данные из БД
        storage.load_existing_data();
        storage
    }

    /// Загружает существующие данные из LevelDB в кэш
    fn load_existing_data(&mut self) {
        println!("🔄 Загрузка существующих блоков из LevelDB...");

        // Загружаем счетчик ключей
        if let Ok(Some(data)) = self.db.get(ReadOptions::new(), NEXT_KEY_COUNTER) {
            if let Ok(counter) = bincode::deserialize::<i32>(&data) {
                self.next_key = counter;
            }
        }

        // Загружаем список хешей блоков
        if let Ok(Some(data)) = self.db.get(ReadOptions::new(), BLOCK_HASHES_KEY) {
            if let Ok(hashes) = bincode::deserialize::<Vec<SerializableH256>>(&data) {
                self.block_hashes = hashes;
                println!("📦 Загружено {} хешей блоков", self.block_hashes.len());
            }
        }

        // Загружаем высоты блоков
        if let Ok(Some(data)) = self.db.get(ReadOptions::new(), BLOCK_HEIGHTS_KEY) {
            if let Ok(heights) = bincode::deserialize::<HashMap<SerializableH256, usize>>(&data) {
                self.block_heights = heights;
                println!(
                    "📊 Загружено {} записей о высотах блоков",
                    self.block_heights.len()
                );
            }
        }

        // Восстанавливаем маппинг хешей в ключи
        for (i, hash) in self.block_hashes.iter().enumerate() {
            self.hash_to_key.insert(*hash, i as i32);
        }

        println!(
            "✅ Загрузка завершена. Всего блоков в БД: {}",
            self.block_hashes.len()
        );
    }

    /// Добавляет новый блок в хранилище
    pub fn add_block(&mut self, block: Block) {
        let hash = block.header.hash;

        // Сериализуем блок для хранения в LevelDB
        let block_data = match bincode::serialize(&block) {
            Ok(data) => data,
            Err(e) => {
                eprintln!("Ошибка сериализации блока: {}", e);
                return;
            }
        };

        // Генерируем ключ для блока
        let block_key = self.next_key;
        self.next_key += 1;

        // Сохраняем блок в БД
        if let Err(e) = self.db.put(WriteOptions::new(), block_key, &block_data) {
            eprintln!("Ошибка сохранения блока в БД: {}", e);
            return;
        }

        // Обновляем кэши
        self.block_hashes.push(hash);
        self.block_heights.insert(hash, self.block_hashes.len() - 1);
        self.hash_to_key.insert(hash, block_key);

        // Сохраняем обновленные метаданные в БД
        self.save_metadata();

        println!("💾 Блок {:?} сохранен в LevelDB", hash);
    }

    /// Получает блок по его хешу
    pub fn get_block(&self, hash: &SerializableH256) -> Option<Block> {
        if let Some(&block_key) = self.hash_to_key.get(hash) {
            match self.db.get(ReadOptions::new(), block_key) {
                Ok(Some(data)) => match bincode::deserialize::<Block>(&data) {
                    Ok(block) => Some(block),
                    Err(e) => {
                        eprintln!("Ошибка десериализации блока: {}", e);
                        None
                    }
                },
                Ok(None) => None,
                Err(e) => {
                    eprintln!("Ошибка чтения блока из БД: {}", e);
                    None
                }
            }
        } else {
            None
        }
    }

    /// Получает количество блоков в хранилище
    pub fn len(&self) -> usize {
        self.block_hashes.len()
    }

    /// Проверяет, пусто ли хранилище
    pub fn is_empty(&self) -> bool {
        self.block_hashes.is_empty()
    }

    /// Получает все блоки из хранилища
    pub fn get_all_blocks(&self) -> Vec<Block> {
        let mut blocks = Vec::new();

        for hash in &self.block_hashes {
            if let Some(block) = self.get_block(hash) {
                blocks.push(block);
            }
        }

        blocks
    }

    /// Получает последний блок в цепи
    pub fn get_last_block(&self) -> Option<Block> {
        if let Some(last_hash) = self.block_hashes.last() {
            self.get_block(last_hash)
        } else {
            None
        }
    }

    /// Получает блок по его высоте (индексу)
    pub fn get_block_by_height(&self, height: usize) -> Option<Block> {
        if height < self.block_hashes.len() {
            let hash = &self.block_hashes[height];
            self.get_block(hash)
        } else {
            None
        }
    }

    /// Получает высоту блока по его хешу
    pub fn get_block_height(&self, hash: &SerializableH256) -> Option<usize> {
        self.block_heights.get(hash).copied()
    }

    /// Проверяет существование блока по хешу
    pub fn contains_block(&self, hash: &SerializableH256) -> bool {
        self.block_heights.contains_key(hash)
    }

    /// Сохраняет метаданные (хеши и высоты) в БД
    fn save_metadata(&self) {
        // Сохраняем счетчик ключей
        if let Ok(counter_data) = bincode::serialize(&self.next_key) {
            let _ = self
                .db
                .put(WriteOptions::new(), NEXT_KEY_COUNTER, &counter_data);
        }

        // Сохраняем список хешей
        if let Ok(hashes_data) = bincode::serialize(&self.block_hashes) {
            let _ = self
                .db
                .put(WriteOptions::new(), BLOCK_HASHES_KEY, &hashes_data);
        }

        // Сохраняем высоты блоков
        if let Ok(heights_data) = bincode::serialize(&self.block_heights) {
            let _ = self
                .db
                .put(WriteOptions::new(), BLOCK_HEIGHTS_KEY, &heights_data);
        }
    }

    /// Очищает всё хранилище (осторожно!)
    pub fn clear(&mut self) {
        println!("⚠️  Очистка всего хранилища блокчейна...");

        // Сохраняем ключи блоков для удаления
        let block_keys: Vec<i32> = self.hash_to_key.values().cloned().collect();

        // Очищаем кэши
        self.block_hashes.clear();
        self.block_heights.clear();
        self.hash_to_key.clear();
        self.next_key = 0;

        // Удаляем метаданные
        let _ = self.db.delete(WriteOptions::new(), NEXT_KEY_COUNTER);
        let _ = self.db.delete(WriteOptions::new(), BLOCK_HASHES_KEY);
        let _ = self.db.delete(WriteOptions::new(), BLOCK_HEIGHTS_KEY);

        // Удаляем все блоки
        for key in block_keys {
            let _ = self.db.delete(WriteOptions::new(), key);
        }

        println!("🗑️  Хранилище очищено");
    }

    /// Получает статистику хранилища
    pub fn get_statistics(&self) -> StorageStatistics {
        StorageStatistics {
            total_blocks: self.block_hashes.len(),
            database_path: "blockchain_data".to_string(),
            cache_size: self.block_heights.len(),
        }
    }
}

/// Статистика хранилища блокчейна
#[derive(Debug, Clone)]
pub struct StorageStatistics {
    /// Общее количество блоков
    pub total_blocks: usize,
    /// Путь к базе данных
    pub database_path: String,
    /// Размер кэша
    pub cache_size: usize,
}

impl Drop for BlockchainStorage {
    fn drop(&mut self) {
        // Убеждаемся, что метаданные сохранены перед закрытием
        self.save_metadata();
        println!("💾 BlockchainStorage закрыт, метаданные сохранены");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{BlockHeader, Transaction};
    use std::fs;

    #[test]
    fn test_storage_creation() {
        let temp_dir = "test_storage_creation";
        let mut storage = BlockchainStorage::new_with_path(temp_dir);

        assert_eq!(storage.len(), 0);
        assert!(storage.is_empty());

        // Очистка
        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_add_and_get_block() {
        let temp_dir = "test_add_get_block";
        let mut storage = BlockchainStorage::new_with_path(temp_dir);

        let hash = SerializableH256::from([1u8; 32]);
        let header = BlockHeader {
            hash,
            ..Default::default()
        };
        let block = Block::new(header, vec![]);

        storage.add_block(block.clone());

        assert_eq!(storage.len(), 1);
        assert!(!storage.is_empty());

        let retrieved_block = storage.get_block(&hash);
        assert!(retrieved_block.is_some());
        assert_eq!(retrieved_block.unwrap().header.hash, hash);

        // Очистка
        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_persistence() {
        let temp_dir = "test_persistence";
        let hash = SerializableH256::from([1u8; 32]);

        // Создаем хранилище и добавляем блок
        {
            let mut storage = BlockchainStorage::new_with_path(temp_dir);
            let header = BlockHeader {
                hash,
                ..Default::default()
            };
            let block = Block::new(header, vec![]);
            storage.add_block(block);
        }

        // Открываем хранилище заново и проверяем, что блок сохранился
        {
            let storage = BlockchainStorage::new_with_path(temp_dir);
            assert_eq!(storage.len(), 1);
            assert!(storage.get_block(&hash).is_some());
        }

        // Очистка
        let _ = fs::remove_dir_all(temp_dir);
    }
}
