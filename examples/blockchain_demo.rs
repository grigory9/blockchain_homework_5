use blockchain_homework_merkle::{Blockchain, BlockchainEngine, BlockchainNode, SerializableH256};
use keccak_hash::H256;
use std::{
    io::{self, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

/// Показывает статистику загруженного блокчейна
fn show_blockchain_loading_info(blockchain: &Arc<Mutex<Blockchain>>) {
    println!("📊 === ИНФОРМАЦИЯ О ЗАГРУЖЕННОМ БЛОКЧЕЙНЕ ===");

    let blockchain_guard = blockchain.lock().unwrap();
    let stats = blockchain_guard.get_storage_statistics();

    println!("📁 Путь к базе данных: {}", stats.database_path);
    println!(
        "🗂️  Всего блоков загружено из LevelDB: {}",
        stats.total_blocks
    );

    if stats.total_blocks > 0 {
        println!("\n🔗 Информация о существующих блоках:");

        // Показываем первые несколько блоков
        let blocks_to_show = std::cmp::min(3, stats.total_blocks);
        for i in 0..blocks_to_show {
            if let Some(block) = blockchain_guard.get_block_by_height(i) {
                println!(
                    "   Блок {}: {:?} ({} транзакций)",
                    i,
                    block.header.hash,
                    block.transactions.len()
                );
            }
        }

        if stats.total_blocks > blocks_to_show {
            println!(
                "   ... и еще {} блоков",
                stats.total_blocks - blocks_to_show
            );
        }

        // Показываем последний блок
        if let Some(last_block) = blockchain_guard.get_last_block() {
            println!(
                "🔚 Последний блок: {:?} ({} транзакций)",
                last_block.header.hash,
                last_block.transactions.len()
            );
        }
    } else {
        println!("📭 LevelDB пуста - начинаем с чистого блокчейна");
    }

    println!(
        "⏰ Текущее время создания блока: {}с",
        blockchain_guard.get_block_creation_time()
    );
    println!(
        "🎯 Целевой размер блока: {} транзакций",
        blockchain_guard.get_block_size()
    );
    println!("============================================\n");
}

fn main() {
    println!("=== Демо Автоматической Финализации Блоков ===");
    println!("Эта демонстрация показывает автоматическую финализацию блоков и адаптацию времени финализации блока");
    println!("Нажмите 'q' + Enter для выхода\n");

    // Создаем компоненты блокчейна (с автоматической загрузкой из LevelDB)
    println!("🔄 Инициализация блокчейна с загрузкой из LevelDB...");
    let blockchain = Arc::new(Mutex::new(Blockchain::new()));
    let node = Arc::new(Mutex::new(BlockchainNode::new(blockchain.clone())));
    let engine = BlockchainEngine::new(node.clone());

    // Показываем информацию о загруженных блоках
    show_blockchain_loading_info(&blockchain);

    // Создаем сигнал для чистого завершения работы
    let stop_signal = Arc::new(AtomicBool::new(false));
    let stop_signal_clone = stop_signal.clone();

    // Запускаем движок блокчейна для автоматической обработки блоков
    engine.start_block_processing();
    {
        let mut node_guard = node.lock().unwrap();
        node_guard.set_running(true);
    }

    // Создаем примеры адресов для транзакций
    let alice = SerializableH256::from([1u8; 32]);
    let bob = SerializableH256::from([2u8; 32]);
    let charlie = SerializableH256::from([3u8; 32]);
    let dave = SerializableH256::from([4u8; 32]);

    println!("👥 Созданы примеры адресов:");
    println!("  Алиса:   {:?}", alice);
    println!("  Боб:     {:?}", bob);
    println!("  Чарли:   {:?}", charlie);
    println!("  Дэйв:    {:?}", dave);
    println!();

    // Запускаем поток ввода для обработки команды выхода
    let input_thread = thread::spawn(move || {
        let mut input = String::new();
        loop {
            input.clear();
            match io::stdin().read_line(&mut input) {
                Ok(_) => {
                    if input.trim().to_lowercase() == "q" {
                        println!("🛑 Получен сигнал выхода, останавливаем...");
                        stop_signal_clone.store(true, Ordering::Relaxed);
                        break;
                    }
                }
                Err(e) => {
                    eprintln!("Ошибка чтения ввода: {}", e);
                    break;
                }
            }
        }
    });

    let mut transaction_counter = 0;
    let mut last_block_count = 0;
    let mut cycle_count = 0;

    while !stop_signal.load(Ordering::Relaxed) {
        cycle_count += 1;

        // Получаем текущее состояние блокчейна
        let state = {
            let node_guard = node.lock().unwrap();
            node_guard.get_blockchain_state()
        };

        // Отображаем текущее состояние
        print!(
            "\r🔄 Цикл {}: Блоков: {}, Текущих ТХ: {}, Время блока: {}с, Целевой размер: {} ТХ",
            cycle_count,
            state.total_blocks,
            state.current_block_transactions,
            state.block_creation_time,
            state.target_block_size
        );
        io::stdout().flush().unwrap();

        // Проверяем, был ли завершен новый блок
        if state.total_blocks > last_block_count {
            println!();
            println!(
                "🎉 Новый блок завершен! Всего блоков: {}",
                state.total_blocks
            );
            println!(
                "⏱️  Время создания блока адаптировано до: {} секунд",
                state.block_creation_time
            );

            if let Some(last_hash) = state.last_finalized_block_hash {
                println!("🔗 Хеш последнего блока: {:?}", last_hash);
            }

            last_block_count = state.total_blocks;
            println!();
        }

        // Добавляем транзакции с разной скоростью для демонстрации адаптации времени
        let tx_to_add = match cycle_count % 30 {
            0..=9 => 1,   // Низкая скорость транзакций
            10..=19 => 3, // Средняя скорость транзакций
            20..=29 => 5, // Высокая скорость транзакций
            _ => 1,
        };

        for _ in 0..tx_to_add {
            transaction_counter += 1;

            // Чередуем разные паттерны транзакций
            let (sender, recipient, amount) = match transaction_counter % 6 {
                0 => (alice, bob, 100 + transaction_counter % 50),
                1 => (bob, charlie, 75 + transaction_counter % 30),
                2 => (charlie, dave, 50 + transaction_counter % 20),
                3 => (dave, alice, 25 + transaction_counter % 15),
                4 => (alice, charlie, 150 + transaction_counter % 100),
                _ => (bob, dave, 200 + transaction_counter % 80),
            };

            let result = {
                let mut node_guard = node.lock().unwrap();
                node_guard.add_transaction(sender, recipient, amount)
            };

            match result {
                Ok(_) => {
                    // Транзакция добавлена успешно
                }
                Err(e) => {
                    println!("\n❌ Не удалось добавить транзакцию: {}", e);
                }
            }
        }

        // Периодически показываем объяснение логики времени
        if cycle_count % 50 == 0 {
            println!();
            println!("📊 Логика Времени Блока:");
            println!("  • Если текущих транзакций > целевого размера → увеличить время блока");
            println!("  • Если текущих транзакций < целевого размера → уменьшить время блока");
            println!("  • Целевой размер: {} транзакций", state.target_block_size);
            println!(
                "  • Текущих транзакций: {}",
                state.current_block_transactions
            );

            if state.current_block_transactions > state.target_block_size {
                println!("  → Время блока УВЕЛИЧИТСЯ (слишком много транзакций)");
            } else if state.current_block_transactions < state.target_block_size {
                println!("  → Время блока УМЕНЬШИТСЯ (слишком мало транзакций)");
            } else {
                println!("  → Время блока останется таким же (оптимальное количество транзакций)");
            }
            println!();
        }

        // Небольшая пауза перед следующей итерацией
        thread::sleep(Duration::from_millis(200));
    }

    // Чистое завершение работы
    println!("\n\n🛑 Остановка движка блокчейна...");
    engine.stop();

    // Ждем завершения потока ввода
    let _ = input_thread.join();

    // Финальная статистика
    let final_state = {
        let node_guard = node.lock().unwrap();
        node_guard.get_blockchain_state()
    };
    println!("\n📈 Финальная Статистика:");
    println!("  Всего блоков создано: {}", final_state.total_blocks);
    println!(
        "  Транзакций в текущем блоке: {}",
        final_state.current_block_transactions
    );
    println!(
        "  Финальное время создания блока: {} секунд",
        final_state.block_creation_time
    );
    println!(
        "  Целевой размер блока: {} транзакций",
        final_state.target_block_size
    );

    // Показываем все хеши блоков
    let all_hashes = {
        let node_guard = node.lock().unwrap();
        node_guard.get_all_block_hashes()
    };
    if !all_hashes.is_empty() {
        println!("\n🔗 Все Хеши Блоков:");
        for (i, hash) in all_hashes.iter().enumerate() {
            println!("  Блок {}: {:?}", i + 1, hash);
        }
    }

    println!("\n💾 === ФИНАЛЬНОЕ СОСТОЯНИЕ LEVELDB ===");
    show_blockchain_loading_info(&blockchain);

    println!("💾 Все блоки сохранены в LevelDB и будут загружены при следующем запуске.");
}
