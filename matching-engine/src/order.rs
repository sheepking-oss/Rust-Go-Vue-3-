use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderType {
    Limit,
    Market,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderStatus {
    Pending,
    Open,
    PartiallyFilled,
    Filled,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: Uuid,
    pub user_id: String,
    pub symbol: String,
    pub side: OrderSide,
    pub order_type: OrderType,
    pub price: u64,
    pub quantity: u64,
    pub filled_quantity: u64,
    pub status: OrderStatus,
    pub timestamp: u64,
    pub sequence: u64,
}

impl Order {
    pub fn new(
        user_id: String,
        symbol: String,
        side: OrderSide,
        order_type: OrderType,
        price: u64,
        quantity: u64,
        sequence: u64,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            symbol,
            side,
            order_type,
            price,
            quantity,
            filled_quantity: 0,
            status: OrderStatus::Pending,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_micros() as u64,
            sequence,
        }
    }

    pub fn remaining_quantity(&self) -> u64 {
        self.quantity.saturating_sub(self.filled_quantity)
    }
}

impl Ord for Order {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.side {
            OrderSide::Buy => match self.price.cmp(&other.price) {
                Ordering::Equal => self.sequence.cmp(&other.sequence),
                Ordering::Greater => Ordering::Less,
                Ordering::Less => Ordering::Greater,
            },
            OrderSide::Sell => match self.price.cmp(&other.price) {
                Ordering::Equal => self.sequence.cmp(&other.sequence),
                ord => ord,
            },
        }
    }
}

impl PartialOrd for Order {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trade {
    pub id: Uuid,
    pub symbol: String,
    pub buyer_order_id: Uuid,
    pub seller_order_id: Uuid,
    pub buyer_user_id: String,
    pub seller_user_id: String,
    pub price: u64,
    pub quantity: u64,
    pub timestamp: u64,
    pub is_buyer_maker: bool,
}

impl Trade {
    pub fn new(
        symbol: String,
        buyer_order_id: Uuid,
        seller_order_id: Uuid,
        buyer_user_id: String,
        seller_user_id: String,
        price: u64,
        quantity: u64,
        is_buyer_maker: bool,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            symbol,
            buyer_order_id,
            seller_order_id,
            buyer_user_id,
            seller_user_id,
            price,
            quantity,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_micros() as u64,
            is_buyer_maker,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBookUpdate {
    pub symbol: String,
    pub bids: Vec<(u64, u64)>,
    pub asks: Vec<(u64, u64)>,
    pub last_price: Option<u64>,
    pub sequence: u64,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WebSocketMessage {
    Subscribe { symbols: Vec<String> },
    Unsubscribe { symbols: Vec<String> },
    OrderBookSnapshot(OrderBookUpdate),
    Trade(Trade),
    OrderUpdate(Order),
}
