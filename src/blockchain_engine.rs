use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

use crate::blockchain_node::BlockchainNode;

/// Движок блокчейна для автоматической обработки блоков
pub struct BlockchainEngine {
    node: Arc<Mutex<BlockchainNode>>, // Ссылка на узел блокчейна
    stop_signal: Arc<AtomicBool>,     // Сигнал для остановки обработки
}

impl BlockchainEngine {
    /// Создает новый движок блокчейна с указанным узлом
    pub fn new(node: Arc<Mutex<BlockchainNode>>) -> Self {
        println!("⚙️  Инициализация движка блокчейна...");
        BlockchainEngine {
            node,
            stop_signal: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Запускает автоматическую обработку блоков в отдельном потоке
    pub fn start_block_processing(&self) {
        let node = self.node.clone();
        let stop_signal = self.stop_signal.clone();

        println!("🚀 Запуск автоматической обработки блоков...");

        thread::spawn(move || {
            loop {
                // Проверяем сигнал остановки
                if stop_signal.load(Ordering::Relaxed) {
                    break;
                }

                // Получаем время создания блока от блокчейна через узел
                let sleep_duration = {
                    let node_guard = node.lock().unwrap();
                    Duration::from_secs(node_guard.get_block_creation_time())
                };

                // Ждем указанное время создания блока
                thread::sleep(sleep_duration);

                // Проверяем еще раз сигнал остановки
                if stop_signal.load(Ordering::Relaxed) {
                    break;
                }

                // Пытаемся завершить блок если есть транзакции
                {
                    let mut node_guard = node.lock().unwrap();
                    if node_guard.get_current_block_transaction_count() > 0 {
                        match node_guard.finalize_current_block() {
                            Ok(block_hash) => {
                                println!("🔗 Движок автоматически завершил блок: {:?}", block_hash);
                            }
                            Err(e) => {
                                println!("❌ Движок не смог завершить блок: {}", e);
                            }
                        }
                    }
                }
            }

            println!("🛑 Движок блокчейна остановлен");
        });
    }

    /// Останавливает автоматическую обработку блоков
    pub fn stop(&self) {
        println!("🛑 Отправка сигнала остановки движка...");
        self.stop_signal.store(true, Ordering::Relaxed);
    }
}
