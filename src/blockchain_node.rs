use std::sync::{Arc, Mutex};

use crate::{
    block::{Address, Block, SerializableH256, Transaction},
    blockchain::Blockchain,
};
use keccak_hash::{keccak, H256};

/// Состояние блокчейна для мониторинга
#[derive(Debug, Clone)]
pub struct BlockchainState {
    pub current_block_transactions: usize, // Количество транзакций в текущем блоке
    pub total_blocks: usize,               // Общее количество блоков
    pub block_creation_time: u64,          // Время создания блока в секундах
    pub target_block_size: usize,          // Целевой размер блока
    pub current_block_hash: H256,          // Хеш текущего блока
    pub last_finalized_block_hash: Option<H256>, // Хеш последнего завершенного блока
}

/// Узел блокчейна управляющий текущим блоком и валидацией транзакций
pub struct BlockchainNode {
    blockchain: Arc<Mutex<Blockchain>>, // Ссылка на основной блокчейн
    current_block: Block,               // Текущий формируемый блок
    transaction_pool: Arc<Mutex<Vec<Transaction>>>, // Пул ожидающих транзакций
    is_running: bool,                   // Статус работы узла
}

impl BlockchainNode {
    /// Создает новый узел блокчейна
    pub fn new(blockchain: Arc<Mutex<Blockchain>>) -> Self {
        println!("🖥️  Инициализация узла блокчейна...");
        BlockchainNode {
            blockchain,
            current_block: Block::default(),
            transaction_pool: Arc::new(Mutex::new(Vec::new())),
            is_running: false,
        }
    }

    /// Валидирует и добавляет новую транзакцию в текущий блок
    pub fn add_transaction(
        &mut self,
        sender: Address,
        recipient: Address,
        amount: u64,
    ) -> Result<H256, String> {
        // Валидация транзакции
        if let Err(e) = self.validate_transaction(sender, recipient, amount) {
            return Err(e);
        }

        // Создание хеша транзакции
        let amount_bytes = amount.to_le_bytes();
        let amount_hash = keccak(&amount_bytes);

        let mut data = Vec::new();
        data.extend_from_slice(sender.as_bytes());
        data.extend_from_slice(recipient.as_bytes());
        data.extend_from_slice(amount_hash.as_bytes());

        let hash = keccak(&data);

        // Создание транзакции
        let transaction = Transaction {
            hash: SerializableH256::from(hash),
            sender: SerializableH256::from(sender),
            recipient: SerializableH256::from(recipient),
            amount,
        };

        // Добавляем в текущий блок
        self.current_block.transactions.push(transaction.clone());

        // Добавляем в пул транзакций
        {
            let mut pool = self.transaction_pool.lock().unwrap();
            pool.push(transaction);
        }

        println!("✅ Транзакция успешно добавлена: {:?}", hash);
        Ok(hash)
    }

    /// Валидирует транзакцию перед добавлением в блок
    fn validate_transaction(
        &self,
        sender: Address,
        recipient: Address,
        amount: u64,
    ) -> Result<(), String> {
        // Базовые правила валидации
        if amount == 0 {
            return Err("Сумма транзакции не может быть нулевой".to_string());
        }

        if sender == recipient {
            return Err("Отправитель и получатель не могут быть одинаковыми".to_string());
        }

        // Дополнительная валидация может быть добавлена здесь:
        // - Проверка достаточности баланса отправителя
        // - Верификация цифровых подписей
        // - Проверка комиссий за транзакцию
        // - Валидация формата адресов

        Ok(())
    }

    /// Завершает текущий блок отправляя его в блокчейн
    pub fn finalize_current_block(&mut self) -> Result<H256, String> {
        if self.current_block.transactions.is_empty() {
            return Err("Нет транзакций для завершения блока".to_string());
        }

        // Вычисляем и устанавливаем хеш блока
        let block_hash = self.calculate_current_block_hash();
        self.current_block.header.hash = SerializableH256::from(block_hash);

        // Устанавливаем хеш родительского блока
        {
            let blockchain = self.blockchain.lock().unwrap();
            if let Some(last_hash) = blockchain.get_last_block_hash() {
                self.current_block.header.parent_hash = SerializableH256::from(last_hash);
            }
        }

        // Отправляем блок в блокчейн для завершения
        let block_to_finalize = std::mem::replace(&mut self.current_block, Block::default());

        {
            let mut blockchain = self.blockchain.lock().unwrap();
            blockchain.finalize_block(block_to_finalize);
        }

        // Очищаем пул транзакций
        {
            let mut pool = self.transaction_pool.lock().unwrap();
            pool.clear();
        }

        println!("🔗 Блок завершен с хешем: {:?}", block_hash);
        Ok(block_hash)
    }

    /// Получает информацию о текущем состоянии блокчейна
    pub fn get_blockchain_state(&self) -> BlockchainState {
        let blockchain = self.blockchain.lock().unwrap();

        let current_block_hash = self.calculate_current_block_hash();
        let last_finalized_block_hash = blockchain.get_last_block_hash();

        BlockchainState {
            current_block_transactions: self.current_block.transactions.len(),
            total_blocks: blockchain.get_block_count(),
            block_creation_time: blockchain.get_block_creation_time(),
            target_block_size: blockchain.get_block_size(),
            current_block_hash,
            last_finalized_block_hash,
        }
    }

    /// Получает информацию о текущем формируемом блоке
    pub fn get_current_block_info(&self) -> Block {
        let mut current_block = self.current_block.clone();
        current_block.header.hash = SerializableH256::from(self.calculate_current_block_hash());

        // Устанавливаем хеш родительского блока
        {
            let blockchain = self.blockchain.lock().unwrap();
            if let Some(last_hash) = blockchain.get_last_block_hash() {
                current_block.header.parent_hash = SerializableH256::from(last_hash);
            }
        }

        current_block
    }

    /// Получает все ожидающие транзакции
    pub fn get_pending_transactions(&self) -> Vec<Transaction> {
        let pool = self.transaction_pool.lock().unwrap();
        pool.iter().cloned().collect()
    }

    /// Получает блок по хешу из блокчейна
    pub fn get_block_by_hash(&self, block_hash: H256) -> Option<Block> {
        let blockchain = self.blockchain.lock().unwrap();
        blockchain.get_block_by_hash(&block_hash)
    }

    /// Получает все хеши блоков в хронологическом порядке
    pub fn get_all_block_hashes(&self) -> Vec<H256> {
        let blockchain = self.blockchain.lock().unwrap();
        blockchain.get_all_block_hashes().clone()
    }

    /// Получает время создания блока из блокчейна
    pub fn get_block_creation_time(&self) -> u64 {
        let blockchain = self.blockchain.lock().unwrap();
        blockchain.get_block_creation_time()
    }

    /// Получает количество транзакций в текущем блоке
    pub fn get_current_block_transaction_count(&self) -> usize {
        self.current_block.transactions.len()
    }

    /// Проверяет работает ли узел в данный момент
    pub fn is_running(&self) -> bool {
        self.is_running
    }

    /// Устанавливает состояние работы узла
    pub fn set_running(&mut self, running: bool) {
        self.is_running = running;
    }

    /// Проверяет нужно ли завершить текущий блок основываясь на количестве транзакций
    pub fn should_finalize_block(&self) -> bool {
        let blockchain = self.blockchain.lock().unwrap();
        self.current_block.transactions.len() >= blockchain.get_block_size()
    }

    // Вспомогательный метод для вычисления хеша текущего блока
    fn calculate_current_block_hash(&self) -> H256 {
        let mut data = Vec::new();
        data.extend_from_slice(self.current_block.header.parent_hash.as_bytes());
        data.extend_from_slice(self.current_block.header.state_root.as_bytes());
        data.extend_from_slice(self.current_block.header.transactions_root.as_bytes());

        // Добавляем хеши транзакций в расчет хеша блока
        for tx in &self.current_block.transactions {
            data.extend_from_slice(tx.hash.as_bytes());
        }

        keccak(&data)
    }
}
