use crate::order::{Order, OrderBookUpdate, OrderSide, OrderStatus, Trade, WebSocketMessage};
use crate::orderbook::{OrderBook, OrderBookManager};
use crossbeam_channel::{unbounded, Receiver, Sender};
use dashmap::DashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::broadcast;
use tracing::{debug, info};

pub enum MatchingCommand {
    NewOrder(Order),
    CancelOrder { symbol: String, order_id: uuid::Uuid },
    GetSnapshot { symbol: String, depth: usize, reply: Sender<OrderBookUpdate> },
}

pub struct MatchingEngine {
    orderbook_manager: Arc<OrderBookManager>,
    command_rx: Receiver<MatchingCommand>,
    trade_tx: broadcast::Sender<Trade>,
    order_update_tx: broadcast::Sender<Order>,
    orderbook_update_tx: broadcast::Sender<OrderBookUpdate>,
    sequence: AtomicU64,
    pending_orders: DashMap<uuid::Uuid, (String, OrderSide)>,
}

impl MatchingEngine {
    pub fn new(
        orderbook_manager: Arc<OrderBookManager>,
        command_rx: Receiver<MatchingCommand>,
        trade_tx: broadcast::Sender<Trade>,
        order_update_tx: broadcast::Sender<Order>,
        orderbook_update_tx: broadcast::Sender<OrderBookUpdate>,
    ) -> Self {
        Self {
            orderbook_manager,
            command_rx,
            trade_tx,
            order_update_tx,
            orderbook_update_tx,
            sequence: AtomicU64::new(1),
            pending_orders: DashMap::new(),
        }
    }

    pub fn run(mut self) {
        info!("Matching engine started");
        
        while let Ok(cmd) = self.command_rx.recv() {
            match cmd {
                MatchingCommand::NewOrder(order) => {
                    self.process_new_order(order);
                }
                MatchingCommand::CancelOrder { symbol, order_id } => {
                    self.process_cancel_order(&symbol, order_id);
                }
                MatchingCommand::GetSnapshot { symbol, depth, reply } => {
                    if let Some(book) = self.orderbook_manager.get(&symbol) {
                        let snapshot = tokio::runtime::Handle::current().block_on(async {
                            book.read().await.get_snapshot(depth)
                        });
                        let _ = reply.send(snapshot);
                    }
                }
            }
        }
    }

    fn process_new_order(&mut self, mut order: Order) {
        let seq = self.sequence.fetch_add(1, Ordering::Relaxed);
        order.sequence = seq;

        debug!("Processing new order: {:?}", order.id);

        let symbol = order.symbol.clone();
        let side = order.side;
        let order_id = order.id;

        self.pending_orders.insert(order_id, (symbol.clone(), side));

        if let Some(book) = self.orderbook_manager.get(&symbol) {
            let rt = tokio::runtime::Handle::current();
            
            rt.block_on(async {
                let mut book_guard = book.write().await;
                
                match order.order_type {
                    crate::order::OrderType::Market => {
                        self.match_market_order(&mut book_guard, order).await;
                    }
                    crate::order::OrderType::Limit => {
                        self.match_limit_order(&mut book_guard, order).await;
                    }
                }

                let snapshot = book_guard.get_snapshot(20);
                let _ = self.orderbook_update_tx.send(snapshot);
            });
        }
    }

    async fn match_limit_order(&mut self, book: &mut OrderBook, mut order: Order) {
        let is_buy = order.side == OrderSide::Buy;
        let order_price = order.price;
        let mut remaining = order.remaining_quantity();

        while remaining > 0 {
            let best_price = if is_buy {
                book.get_best_ask().map(|(p, _)| p)
            } else {
                book.get_best_bid().map(|(p, _)| p)
            };

            let Some(best_price) = best_price else { break };

            let can_match = if is_buy {
                order_price >= best_price
            } else {
                order_price <= best_price
            };

            if !can_match {
                break;
            }

            let price_level = if is_buy {
                book.asks.get_mut(&best_price)
            } else {
                book.bids.get_mut(&best_price)
            };

            let Some(level) = price_level else { break };

            while remaining > 0 && !level.orders.is_empty() {
                let maker_order = &mut level.orders[0];
                let fill_qty = std::cmp::min(remaining, maker_order.remaining_quantity());

                if fill_qty > 0 {
                    let trade = Trade::new(
                        book.symbol.clone(),
                        if is_buy { order.id } else { maker_order.id },
                        if is_buy { maker_order.id } else { order.id },
                        if is_buy { order.user_id.clone() } else { maker_order.user_id.clone() },
                        if is_buy { maker_order.user_id.clone() } else { order.user_id.clone() },
                        best_price,
                        fill_qty,
                        !is_buy,
                    );

                    order.filled_quantity += fill_qty;
                    maker_order.filled_quantity += fill_qty;
                    level.total_quantity -= fill_qty;
                    remaining -= fill_qty;
                    book.last_price = Some(best_price);

                    debug!("Trade executed: price={}, qty={}", best_price, fill_qty);

                    let _ = self.trade_tx.send(trade.clone());

                    if maker_order.remaining_quantity() == 0 {
                        maker_order.status = OrderStatus::Filled;
                        let _ = self.order_update_tx.send(maker_order.clone());
                        level.orders.remove(0);
                    } else {
                        maker_order.status = OrderStatus::PartiallyFilled;
                        let _ = self.order_update_tx.send(maker_order.clone());
                    }
                }
            }

            if level.is_empty() {
                if is_buy {
                    book.asks.remove(&best_price);
                } else {
                    book.bids.remove(&best_price);
                }
            }
        }

        if remaining > 0 {
            order.status = if order.filled_quantity > 0 {
                OrderStatus::PartiallyFilled
            } else {
                OrderStatus::Open
            };
            book.add_order(order.clone());
        } else {
            order.status = OrderStatus::Filled;
        }

        let _ = self.order_update_tx.send(order);
        book.increment_sequence();
    }

    async fn match_market_order(&mut self, book: &mut OrderBook, mut order: Order) {
        let is_buy = order.side == OrderSide::Buy;
        let mut remaining = order.remaining_quantity();

        while remaining > 0 {
            let best_price = if is_buy {
                book.get_best_ask().map(|(p, _)| p)
            } else {
                book.get_best_bid().map(|(p, _)| p)
            };

            let Some(best_price) = best_price else { break };

            let price_level = if is_buy {
                book.asks.get_mut(&best_price)
            } else {
                book.bids.get_mut(&best_price)
            };

            let Some(level) = price_level else { break };

            while remaining > 0 && !level.orders.is_empty() {
                let maker_order = &mut level.orders[0];
                let fill_qty = std::cmp::min(remaining, maker_order.remaining_quantity());

                if fill_qty > 0 {
                    let trade = Trade::new(
                        book.symbol.clone(),
                        if is_buy { order.id } else { maker_order.id },
                        if is_buy { maker_order.id } else { order.id },
                        if is_buy { order.user_id.clone() } else { maker_order.user_id.clone() },
                        if is_buy { maker_order.user_id.clone() } else { order.user_id.clone() },
                        best_price,
                        fill_qty,
                        !is_buy,
                    );

                    order.filled_quantity += fill_qty;
                    maker_order.filled_quantity += fill_qty;
                    level.total_quantity -= fill_qty;
                    remaining -= fill_qty;
                    book.last_price = Some(best_price);

                    let _ = self.trade_tx.send(trade.clone());

                    if maker_order.remaining_quantity() == 0 {
                        maker_order.status = OrderStatus::Filled;
                        let _ = self.order_update_tx.send(maker_order.clone());
                        level.orders.remove(0);
                    } else {
                        maker_order.status = OrderStatus::PartiallyFilled;
                        let _ = self.order_update_tx.send(maker_order.clone());
                    }
                }
            }

            if level.is_empty() {
                if is_buy {
                    book.asks.remove(&best_price);
                } else {
                    book.bids.remove(&best_price);
                }
            }
        }

        order.status = if remaining == 0 {
            OrderStatus::Filled
        } else if order.filled_quantity > 0 {
            OrderStatus::PartiallyFilled
        } else {
            OrderStatus::Open
        };

        let _ = self.order_update_tx.send(order);
        book.increment_sequence();
    }

    fn process_cancel_order(&mut self, symbol: &str, order_id: uuid::Uuid) {
        debug!("Cancelling order: {:?}", order_id);
        
        if let Some(book) = self.orderbook_manager.get(symbol) {
            let rt = tokio::runtime::Handle::current();
            
            rt.block_on(async {
                let mut book_guard = book.write().await;
                
                if let Some((symbol, side)) = self.pending_orders.get(&order_id).map(|r| r.clone()) {
                    let levels = match side {
                        OrderSide::Buy => &mut book_guard.bids,
                        OrderSide::Sell => &mut book_guard.asks,
                    };

                    for (_, level) in levels.iter_mut() {
                        if let Some(mut order) = level.remove_order(order_id) {
                            order.status = OrderStatus::Cancelled;
                            let _ = self.order_update_tx.send(order);
                            break;
                        }
                    }

                    self.pending_orders.remove(&order_id);
                }

                let snapshot = book_guard.get_snapshot(20);
                let _ = self.orderbook_update_tx.send(snapshot);
            });
        }
    }
}

pub fn create_matching_channels() -> (Sender<MatchingCommand>, Receiver<MatchingCommand>) {
    unbounded()
}
