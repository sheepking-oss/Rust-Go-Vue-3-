use crate::order::{Order, OrderBookUpdate, OrderSide, OrderStatus};
use dashmap::DashMap;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tracing::debug;

pub struct PriceLevel {
    pub price: u64,
    pub orders: Vec<Order>,
    total_quantity: AtomicU64,
}

impl PriceLevel {
    pub fn new(price: u64) -> Self {
        Self {
            price,
            orders: Vec::new(),
            total_quantity: AtomicU64::new(0),
        }
    }

    #[inline(always)]
    pub fn total_quantity(&self) -> u64 {
        self.total_quantity.load(Ordering::Acquire)
    }

    pub fn add_order(&mut self, order: Order) {
        let qty = order.remaining_quantity();
        self.orders.push(order);
        self.total_quantity.fetch_add(qty, Ordering::Release);
    }

    pub fn remove_order(&mut self, order_id: uuid::Uuid) -> Option<Order> {
        if let Some(pos) = self.orders.iter().position(|o| o.id == order_id) {
            let order = self.orders.remove(pos);
            let qty = order.remaining_quantity();
            self.total_quantity.fetch_sub(qty, Ordering::Release);
            Some(order)
        } else {
            None
        }
    }

    pub fn update_partial_fill(&mut self, fill_qty: u64) {
        debug_assert!(self.orders.len() > 0);
        self.total_quantity.fetch_sub(fill_qty, Ordering::Release);
    }

    pub fn is_empty(&self) -> bool {
        self.orders.is_empty()
    }

    pub fn total_quantity_snapshot(&self) -> u64 {
        self.total_quantity()
    }
}

pub struct OrderBook {
    pub symbol: String,
    pub bids: BTreeMap<u64, PriceLevel>,
    pub asks: BTreeMap<u64, PriceLevel>,
    sequence: AtomicU64,
    last_price: AtomicU64,
}

impl OrderBook {
    pub fn new(symbol: String) -> Self {
        Self {
            symbol,
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            sequence: AtomicU64::new(1),
            last_price: AtomicU64::new(0),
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
        self.bids.iter().next_back().map(|(price, level)| (*price, level.total_quantity()))
    }

    pub fn get_best_ask(&self) -> Option<(u64, u64)> {
        self.asks.iter().next().map(|(price, level)| (*price, level.total_quantity()))
    }

    pub fn last_price(&self) -> Option<u64> {
        let price = self.last_price.load(Ordering::Acquire);
        if price > 0 {
            Some(price)
        } else {
            None
        }
    }

    pub fn set_last_price(&self, price: u64) {
        self.last_price.store(price, Ordering::Release);
    }

    pub fn get_snapshot(&self, depth: usize) -> OrderBookUpdate {
        let bids: Vec<(u64, u64)> = self
            .bids
            .iter()
            .rev()
            .take(depth)
            .map(|(price, level)| (*price, level.total_quantity_snapshot()))
            .collect();

        let asks: Vec<(u64, u64)> = self
            .asks
            .iter()
            .take(depth)
            .map(|(price, level)| (*price, level.total_quantity_snapshot()))
            .collect();

        OrderBookUpdate {
            symbol: self.symbol.clone(),
            bids,
            asks,
            last_price: self.last_price(),
            sequence: self.sequence.load(Ordering::Acquire),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_micros() as u64,
        }
    }

    pub fn increment_sequence(&self) -> u64 {
        self.sequence.fetch_add(1, Ordering::Release)
    }
}

pub struct OrderBookMap {
    books: DashMap<String, Arc<OrderBookInner>>,
}

pub struct OrderBookInner {
    orderbook: std::sync::Mutex<OrderBook>,
}

impl OrderBookInner {
    pub fn new(symbol: String) -> Self {
        Self {
            orderbook: std::sync::Mutex::new(OrderBook::new(symbol)),
        }
    }

    pub fn with_lock<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut OrderBook) -> R,
    {
        let mut guard = self.orderbook.lock().unwrap();
        f(&mut guard)
    }

    pub fn read_snapshot(&self, depth: usize) -> OrderBookUpdate {
        let guard = self.orderbook.lock().unwrap();
        guard.get_snapshot(depth)
    }
}

impl OrderBookMap {
    pub fn new() -> Self {
        Self {
            books: DashMap::new(),
        }
    }

    pub fn get_or_create(&self, symbol: &str) -> Arc<OrderBookInner> {
        self.books
            .entry(symbol.to_string())
            .or_insert_with(|| Arc::new(OrderBookInner::new(symbol.to_string())))
            .clone()
    }

    pub fn get(&self, symbol: &str) -> Option<Arc<OrderBookInner>> {
        self.books.get(symbol).map(|r| r.clone())
    }

    pub fn list_symbols(&self) -> Vec<String> {
        self.books.iter().map(|r| r.key().clone()).collect()
    }
}

impl Default for OrderBookMap {
    fn default() -> Self {
        Self::new()
    }
}

pub struct SingleThreadedOrderBooks {
    books: BTreeMap<String, OrderBook>,
}

impl SingleThreadedOrderBooks {
    pub fn new() -> Self {
        Self {
            books: BTreeMap::new(),
        }
    }

    pub fn get_or_create(&mut self, symbol: &str) -> &mut OrderBook {
        if !self.books.contains_key(symbol) {
            self.books.insert(symbol.to_string(), OrderBook::new(symbol.to_string()));
        }
        self.books.get_mut(symbol).unwrap()
    }

    pub fn get(&mut self, symbol: &str) -> Option<&mut OrderBook> {
        self.books.get_mut(symbol)
    }

    pub fn get_snapshot(&self, symbol: &str, depth: usize) -> Option<OrderBookUpdate> {
        self.books.get(symbol).map(|book| book.get_snapshot(depth))
    }
}

impl Default for SingleThreadedOrderBooks {
    fn default() -> Self {
        Self::new()
    }
}
