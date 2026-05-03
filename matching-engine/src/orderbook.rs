use crate::order::{Order, OrderBookUpdate, OrderSide, OrderStatus};
use dashmap::DashMap;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tracing::debug;

pub struct PriceLevel {
    pub price: u64,
    pub orders: Vec<Order>,
    pub total_quantity: u64,
}

impl PriceLevel {
    pub fn new(price: u64) -> Self {
        Self {
            price,
            orders: Vec::new(),
            total_quantity: 0,
        }
    }

    pub fn add_order(&mut self, order: Order) {
        self.total_quantity += order.remaining_quantity();
        self.orders.push(order);
    }

    pub fn remove_order(&mut self, order_id: uuid::Uuid) -> Option<Order> {
        if let Some(pos) = self.orders.iter().position(|o| o.id == order_id) {
            let order = self.orders.remove(pos);
            self.total_quantity -= order.remaining_quantity();
            Some(order)
        } else {
            None
        }
    }

    pub fn is_empty(&self) -> bool {
        self.orders.is_empty()
    }
}

pub struct OrderBook {
    pub symbol: String,
    pub bids: BTreeMap<u64, PriceLevel>,
    pub asks: BTreeMap<u64, PriceLevel>,
    pub sequence: AtomicU64,
    pub last_price: Option<u64>,
}

impl OrderBook {
    pub fn new(symbol: String) -> Self {
        Self {
            symbol,
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            sequence: AtomicU64::new(1),
            last_price: None,
        }
    }

    pub fn add_order(&mut self, mut order: Order) {
        order.status = OrderStatus::Open;
        let side = order.side;
        let price = order.price;
        let quantity = order.remaining_quantity();

        debug!(
            "Adding {} order: price={}, quantity={}",
            match side {
                OrderSide::Buy => "BUY",
                OrderSide::Sell => "SELL",
            },
            price,
            quantity
        );

        match side {
            OrderSide::Buy => {
                self.bids.entry(price).or_insert_with(|| PriceLevel::new(price)).add_order(order);
            }
            OrderSide::Sell => {
                self.asks.entry(price).or_insert_with(|| PriceLevel::new(price)).add_order(order);
            }
        }
    }

    pub fn get_best_bid(&self) -> Option<(u64, u64)> {
        self.bids.iter().next_back().map(|(price, level)| (*price, level.total_quantity))
    }

    pub fn get_best_ask(&self) -> Option<(u64, u64)> {
        self.asks.iter().next().map(|(price, level)| (*price, level.total_quantity))
    }

    pub fn get_snapshot(&self, depth: usize) -> OrderBookUpdate {
        let bids: Vec<(u64, u64)> = self
            .bids
            .iter()
            .rev()
            .take(depth)
            .map(|(price, level)| (*price, level.total_quantity))
            .collect();

        let asks: Vec<(u64, u64)> = self
            .asks
            .iter()
            .take(depth)
            .map(|(price, level)| (*price, level.total_quantity))
            .collect();

        OrderBookUpdate {
            symbol: self.symbol.clone(),
            bids,
            asks,
            last_price: self.last_price,
            sequence: self.sequence.load(Ordering::Relaxed),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_micros() as u64,
        }
    }

    pub fn increment_sequence(&self) -> u64 {
        self.sequence.fetch_add(1, Ordering::Relaxed)
    }
}

pub struct OrderBookManager {
    books: DashMap<String, Arc<tokio::sync::RwLock<OrderBook>>>,
}

impl OrderBookManager {
    pub fn new() -> Self {
        Self {
            books: DashMap::new(),
        }
    }

    pub fn get_or_create(&self, symbol: &str) -> Arc<tokio::sync::RwLock<OrderBook>> {
        self.books
            .entry(symbol.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::RwLock::new(OrderBook::new(symbol.to_string()))))
            .clone()
    }

    pub fn get(&self, symbol: &str) -> Option<Arc<tokio::sync::RwLock<OrderBook>>> {
        self.books.get(symbol).map(|r| r.clone())
    }

    pub fn list_symbols(&self) -> Vec<String> {
        self.books.iter().map(|r| r.key().clone()).collect()
    }
}

impl Default for OrderBookManager {
    fn default() -> Self {
        Self::new()
    }
}
