use matching_engine::config::Config;
use matching_engine::matching::{create_matching_channels, MatchingCommand, MatchingEngine};
use matching_engine::order::{Order, OrderBookUpdate, Trade};
use matching_engine::orderbook::OrderBookManager;
use matching_engine::websocket::{MarketDataBroadcaster, WebSocketServer};
use std::sync::Arc;
use tokio::sync::broadcast;
use tracing_subscriber;

mod api;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    
    let config = Config::default();
    let orderbook_manager = Arc::new(OrderBookManager::new());
    let (matching_tx, matching_rx) = create_matching_channels();
    
    let (trade_tx, trade_rx) = broadcast::channel(10000);
    let (order_update_tx, order_update_rx) = broadcast::channel(10000);
    let (orderbook_update_tx, orderbook_update_rx) = broadcast::channel(1000);
    
    let ws_trade_rx = trade_tx.subscribe();
    let ws_order_rx = order_update_tx.subscribe();
    let ws_ob_rx = orderbook_update_tx.subscribe();
    
    let broadcaster_trade_rx = trade_tx.subscribe();
    let broadcaster_order_rx = order_update_tx.subscribe();
    let broadcaster_ob_rx = orderbook_update_tx.subscribe();
    
    let matching_engine = MatchingEngine::new(
        orderbook_manager.clone(),
        matching_rx,
        trade_tx,
        order_update_tx,
        orderbook_update_tx,
    );
    
    std::thread::spawn(move || {
        matching_engine.run();
    });
    
    let ws_server = WebSocketServer::new(
        orderbook_manager.clone(),
        matching_tx.clone(),
        ws_trade_rx,
        ws_order_rx,
        ws_ob_rx,
    );
    
    let connections = ws_server.connections.clone();
    
    tokio::spawn(async move {
        ws_server.run(config.websocket_port).await;
    });
    
    let broadcaster = MarketDataBroadcaster::new(
        connections,
        broadcaster_trade_rx,
        broadcaster_order_rx,
        broadcaster_ob_rx,
    );
    
    tokio::spawn(async move {
        broadcaster.run().await;
    });
    
    api::start_api_server(orderbook_manager, matching_tx, config.api_port).await;
}
