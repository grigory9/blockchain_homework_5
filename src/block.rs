use keccak_hash::H256;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Обертка для H256 с поддержкой сериализации
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SerializableH256(pub H256);

impl From<H256> for SerializableH256 {
    fn from(h: H256) -> Self {
        SerializableH256(h)
    }
}

impl From<SerializableH256> for H256 {
    fn from(h: SerializableH256) -> Self {
        h.0
    }
}

impl From<[u8; 32]> for SerializableH256 {
    fn from(bytes: [u8; 32]) -> Self {
        SerializableH256(H256::from(bytes))
    }
}

impl SerializableH256 {
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

impl Serialize for SerializableH256 {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.0.as_bytes().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for SerializableH256 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let bytes: [u8; 32] = Deserialize::deserialize(deserializer)?;
        Ok(SerializableH256(H256::from(bytes)))
    }
}

/// Заголовок блока содержащий основные метаданные
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct BlockHeader {
    pub hash: SerializableH256,              // Хеш текущего блока
    pub parent_hash: SerializableH256,       // Хеш родительского блока
    pub state_root: SerializableH256,        // Корень состояния
    pub transactions_root: SerializableH256, // Корень дерева транзакций
}

/// Тип адреса представленный как SerializableH256
pub type Address = SerializableH256;

/// Структура транзакции в блокчейне
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub hash: SerializableH256, // Хеш транзакции
    pub sender: Address,        // Адрес отправителя
    pub recipient: Address,     // Адрес получателя
    pub amount: u64,            // Сумма перевода
}

/// Структура блока содержащая заголовок и транзакции
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Block {
    pub header: BlockHeader,            // Заголовок блока
    pub transactions: Vec<Transaction>, // Список транзакций
}

impl Block {
    /// Создает новый блок с заданным заголовком и транзакциями
    pub fn new(header: BlockHeader, transactions: Vec<Transaction>) -> Self {
        Block {
            header,
            transactions,
        }
    }
}
