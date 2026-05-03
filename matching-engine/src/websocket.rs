use crate::matching::{create_matching_channels, MatchingCommand, MatchingEngine};
use crate::order::{Order, OrderBookUpdate, Trade, WebSocketMessage};
use crate::orderbook::OrderBookManager;
use crossbeam_channel::Sender;
use dashmap::DashMap;
use futures_util::{SinkExt, StreamExt};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, RwLock};
use tokio_tungstenite::{accept_async, tungstenite::protocol::Message};
use tracing::{debug, error, info};

pub struct WebSocketServer {
    orderbook_manager: Arc<OrderBookManager>,
    matching_tx: Sender<MatchingCommand>,
    trade_rx: broadcast::Receiver<Trade>,
    order_update_rx: broadcast::Receiver<Order>,
    orderbook_update_rx: broadcast::Receiver<OrderBookUpdate>,
    connections: Arc<DashMap<String, ConnectionState>>,
    client_counter: AtomicU64,
}

struct ConnectionState {
    id: String,
    symbols: Vec<String>,
    sender: tokio::sync::mpsc::UnboundedSender<Message>,
}

impl WebSocketServer {
    pub fn new(
        orderbook_manager: Arc<OrderBookManager>,
        matching_tx: Sender<MatchingCommand>,
        trade_rx: broadcast::Receiver<Trade>,
        order_update_rx: broadcast::Receiver<Order>,
        orderbook_update_rx: broadcast::Receiver<OrderBookUpdate>,
    ) -> Self {
        Self {
            orderbook_manager,
            matching_tx,
            trade_rx,
            order_update_rx,
            orderbook_update_rx,
            connections: Arc::new(DashMap::new()),
            client_counter: AtomicU64::new(1),
        }
    }

    pub async fn run(&mut self, port: u16) {
        let addr = format!("0.0.0.0:{}", port);
        let listener = TcpListener::bind(&addr).await.expect("Failed to bind");
        info!("WebSocket server listening on {}", addr);

        let connections = self.connections.clone();
        tokio::spawn(async move {
            Self::broadcast_loop(connections).await;
        });

        while let Ok((stream, addr)) = listener.accept().await {
            info!("New connection from {}", addr);
            self.handle_connection(stream, addr).await;
        }
    }

    async fn handle_connection(&mut self, stream: TcpStream, addr: std::net::SocketAddr) {
        let client_id = format!("client-{}", self.client_counter.fetch_add(1, Ordering::Relaxed));
        
        match accept_async(stream).await {
            Ok(ws_stream) => {
                let (write, read) = ws_stream.split();
                let (tx, rx) = tokio::sync::mpsc::unbounded_channel();

                let state = ConnectionState {
                    id: client_id.clone(),
                    symbols: Vec::new(),
                    sender: tx,
                };

                self.connections.insert(client_id.clone(), state);

                tokio::spawn(Self::write_loop(rx, write));
                tokio::spawn(Self::read_loop(
                    read,
                    client_id,
                    self.connections.clone(),
                    self.orderbook_manager.clone(),
                    self.matching_tx.clone(),
                ));
            }
            Err(e) => {
                error!("Failed to accept WebSocket connection from {}: {}", addr, e);
            }
        }
    }

    async fn read_loop(
        mut read: futures_util::stream::SplitStream<tokio_tungstenite::WebSocketStream<TcpStream>>,
        client_id: String,
        connections: Arc<DashMap<String, ConnectionState>>,
        orderbook_manager: Arc<OrderBookManager>,
        matching_tx: Sender<MatchingCommand>,
    ) {
        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Err(e) = Self::handle_client_message(
                        &text,
                        &client_id,
                        &connections,
                        &orderbook_manager,
                        &matching_tx,
                    ).await {
                        error!("Error handling message from {}: {}", client_id, e);
                    }
                }
                Ok(Message::Close(_)) => {
                    info!("Client {} disconnected", client_id);
                    connections.remove(&client_id);
                    break;
                }
                Err(e) => {
                    error!("WebSocket error for client {}: {}", client_id, e);
                    connections.remove(&client_id);
                    break;
                }
                _ => {}
            }
        }
    }

    async fn handle_client_message(
        text: &str,
        client_id: &str,
        connections: &Arc<DashMap<String, ConnectionState>>,
        orderbook_manager: &Arc<OrderBookManager>,
        matching_tx: &Sender<MatchingCommand>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let message: WebSocketMessage = serde_json::from_str(text)?;

        match message {
            WebSocketMessage::Subscribe { symbols } => {
                if let Some(mut state) = connections.get_mut(client_id) {
                    state.symbols.extend(symbols.clone());
                    state.symbols.dedup();
                    
                    for symbol in &symbols {
                        let (snapshot_tx, snapshot_rx) = crossbeam_channel::unbounded();
                        let _ = matching_tx.send(MatchingCommand::GetSnapshot {
                            symbol: symbol.clone(),
                            depth: 20,
                            reply: snapshot_tx,
                        });
                        
                        if let Ok(snapshot) = snapshot_rx.recv_timeout(std::time::Duration::from_secs(1)) {
                            let msg = WebSocketMessage::OrderBookSnapshot(snapshot);
                            let json = serde_json::to_string(&msg)?;
                            let _ = state.sender.send(Message::Text(json));
                        }
                    }
                    
                    debug!("Client {} subscribed to: {:?}", client_id, symbols);
                }
            }
            WebSocketMessage::Unsubscribe { symbols } => {
                if let Some(mut state) = connections.get_mut(client_id) {
                    state.symbols.retain(|s| !symbols.contains(s));
                    debug!("Client {} unsubscribed from: {:?}", client_id, symbols);
                }
            }
            _ => {}
        }

        Ok(())
    }

    async fn write_loop(
        mut rx: tokio::sync::mpsc::UnboundedReceiver<Message>,
        mut write: futures_util::sink::SplitSink<tokio_tungstenite::WebSocketStream<TcpStream>, Message>,
    ) {
        while let Some(msg) = rx.recv().await {
            if let Err(e) = write.send(msg).await {
                error!("Error writing to WebSocket: {}", e);
                break;
            }
        }
    }

    async fn broadcast_loop(_connections: Arc<DashMap<String, ConnectionState>>) {
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
        }
    }
}

pub struct MarketDataBroadcaster {
    connections: Arc<DashMap<String, ConnectionState>>,
    trade_rx: broadcast::Receiver<Trade>,
    order_update_rx: broadcast::Receiver<Order>,
    orderbook_update_rx: broadcast::Receiver<OrderBookUpdate>,
}

impl MarketDataBroadcaster {
    pub fn new(
        connections: Arc<DashMap<String, ConnectionState>>,
        trade_rx: broadcast::Receiver<Trade>,
        order_update_rx: broadcast::Receiver<Order>,
        orderbook_update_rx: broadcast::Receiver<OrderBookUpdate>,
    ) -> Self {
        Self {
            connections,
            trade_rx,
            order_update_rx,
            orderbook_update_rx,
        }
    }

    pub async fn run(mut self) {
        loop {
            tokio::select! {
                trade = self.trade_rx.recv() => {
                    if let Ok(trade) = trade {
                        self.broadcast_trade(trade).await;
                    }
                }
                _order = self.order_update_rx.recv() => {}
                ob_update = self.orderbook_update_rx.recv() => {
                    if let Ok(update) = ob_update {
                        self.broadcast_orderbook(update).await;
                    }
                }
            }
        }
    }

    async fn broadcast_trade(&self, trade: Trade) {
        let msg = WebSocketMessage::Trade(trade.clone());
        if let Ok(json) = serde_json::to_string(&msg) {
            for item in self.connections.iter() {
                let state = item.value();
                if state.symbols.contains(&trade.symbol) {
                    let _ = state.sender.send(Message::Text(json.clone()));
                }
            }
        }
    }

    async fn broadcast_orderbook(&self, update: OrderBookUpdate) {
        let msg = WebSocketMessage::OrderBookSnapshot(update.clone());
        if let Ok(json) = serde_json::to_string(&msg) {
            for item in self.connections.iter() {
                let state = item.value();
                if state.symbols.contains(&update.symbol) {
                    let _ = state.sender.send(Message::Text(json.clone()));
                }
            }
        }
    }
}
