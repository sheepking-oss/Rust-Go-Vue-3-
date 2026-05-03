use crate::matching::MatchingCommand;
use crate::order::{Order, OrderBookUpdate, OrderSide, OrderType};
use crate::orderbook::OrderBookManager;
use crossbeam_channel::Sender;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use warp::Filter;
use tracing::{debug, info};

#[derive(Debug, Deserialize)]
struct PlaceOrderRequest {
    user_id: String,
    symbol: String,
    side: String,
    order_type: Option<String>,
    price: Option<u64>,
    quantity: u64,
}

#[derive(Debug, Serialize)]
struct PlaceOrderResponse {
    success: bool,
    order_id: Option<String>,
    message: String,
}

#[derive(Debug, Serialize)]
struct OrderBookSnapshotResponse {
    success: bool,
    symbol: String,
    bids: Vec<(u64, u64)>,
    asks: Vec<(u64, u64)>,
    last_price: Option<u64>,
    sequence: u64,
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    success: bool,
    message: String,
}

fn json_response<T: Serialize>(val: T) -> impl warp::Reply {
    warp::reply::json(&val)
}

fn with_matching_tx(
    tx: Sender<MatchingCommand>,
) -> impl Filter<Extract = (Sender<MatchingCommand>,), Error = std::convert::Infallible> + Clone {
    warp::any().map(move || tx.clone())
}

fn with_orderbook_manager(
    ob: Arc<OrderBookManager>,
) -> impl Filter<Extract = (Arc<OrderBookManager>,), Error = std::convert::Infallible> + Clone {
    warp::any().map(move || ob.clone())
}

fn with_cors() -> impl Filter<Extract = (), Error = warp::Rejection> + Clone {
    warp::cors()
        .allow_any_origin()
        .allow_methods(vec!["GET", "POST", "OPTIONS"])
        .allow_headers(vec!["content-type", "authorization"])
}

pub async fn start_api_server(
    orderbook_manager: Arc<OrderBookManager>,
    matching_tx: Sender<MatchingCommand>,
    port: u16,
) {
    let health = warp::path!("health")
        .and(warp::get())
        .map(|| warp::reply::json(&serde_json::json!({"status": "ok"})));
    
    let place_order = warp::path!("orders")
        .and(warp::post())
        .and(warp::body::json())
        .and(with_matching_tx(matching_tx.clone()))
        .and_then(handle_place_order);
    
    let cancel_order = warp::path!("orders" / String / String)
        .and(warp::delete())
        .and(with_matching_tx(matching_tx.clone()))
        .and_then(handle_cancel_order);
    
    let orderbook = warp::path!("orderbook" / String)
        .and(warp::get())
        .and(with_orderbook_manager(orderbook_manager.clone()))
        .and(with_matching_tx(matching_tx.clone()))
        .and_then(handle_orderbook);
    
    let routes = health
        .or(place_order)
        .or(cancel_order)
        .or(orderbook)
        .with(with_cors())
        .with(warp::log("api"));
    
    info!("API server starting on port {}", port);
    warp::serve(routes).run(([0, 0, 0, 0], port)).await;
}

async fn handle_place_order(
    req: PlaceOrderRequest,
    matching_tx: Sender<MatchingCommand>,
) -> Result<impl warp::Reply, std::convert::Infallible> {
    debug!("Place order request: {:?}", req);
    
    let side = match req.side.to_uppercase().as_str() {
        "BUY" => OrderSide::Buy,
        "SELL" => OrderSide::Sell,
        _ => {
            return Ok(json_response(ErrorResponse {
                success: false,
                message: "Invalid order side".to_string(),
            }));
        }
    };
    
    let order_type = match req.order_type.unwrap_or_else(|| "LIMIT".to_string()).to_uppercase().as_str() {
        "LIMIT" => OrderType::Limit,
        "MARKET" => OrderType::Market,
        _ => {
            return Ok(json_response(ErrorResponse {
                success: false,
                message: "Invalid order type".to_string(),
            }));
        }
    };
    
    let price = if order_type == OrderType::Limit {
        match req.price {
            Some(p) if p > 0 => p,
            _ => {
                return Ok(json_response(ErrorResponse {
                    success: false,
                    message: "Limit order requires valid price".to_string(),
                }));
            }
        }
    } else {
        0
    };
    
    if req.quantity == 0 {
        return Ok(json_response(ErrorResponse {
            success: false,
            message: "Quantity must be greater than 0".to_string(),
        }));
    }
    
    let order = Order::new(
        req.user_id,
        req.symbol,
        side,
        order_type,
        price,
        req.quantity,
        0,
    );
    
    let order_id = order.id.to_string();
    
    match matching_tx.send(MatchingCommand::NewOrder(order)) {
        Ok(_) => {
            Ok(json_response(PlaceOrderResponse {
                success: true,
                order_id: Some(order_id),
                message: "Order accepted".to_string(),
            }))
        }
        Err(e) => {
            Ok(json_response(ErrorResponse {
                success: false,
                message: format!("Failed to place order: {}", e),
            }))
        }
    }
}

async fn handle_cancel_order(
    symbol: String,
    order_id: String,
    matching_tx: Sender<MatchingCommand>,
) -> Result<impl warp::Reply, std::convert::Infallible> {
    match uuid::Uuid::parse_str(&order_id) {
        Ok(uuid) => {
            let _ = matching_tx.send(MatchingCommand::CancelOrder {
                symbol,
                order_id: uuid,
            });
            
            Ok(json_response(PlaceOrderResponse {
                success: true,
                order_id: Some(order_id),
                message: "Cancel request accepted".to_string(),
            }))
        }
        Err(_) => {
            Ok(json_response(ErrorResponse {
                success: false,
                message: "Invalid order ID".to_string(),
            }))
        }
    }
}

async fn handle_orderbook(
    symbol: String,
    _orderbook_manager: Arc<OrderBookManager>,
    matching_tx: Sender<MatchingCommand>,
) -> Result<impl warp::Reply, std::convert::Infallible> {
    let (snapshot_tx, snapshot_rx) = crossbeam_channel::unbounded();
    
    match matching_tx.send(MatchingCommand::GetSnapshot {
        symbol: symbol.clone(),
        depth: 20,
        reply: snapshot_tx,
    }) {
        Ok(_) => {
            match snapshot_rx.recv_timeout(std::time::Duration::from_secs(1)) {
                Ok(snapshot) => {
                    Ok(json_response(OrderBookSnapshotResponse {
                        success: true,
                        symbol: snapshot.symbol,
                        bids: snapshot.bids,
                        asks: snapshot.asks,
                        last_price: snapshot.last_price,
                        sequence: snapshot.sequence,
                    }))
                }
                Err(_) => {
                    Ok(json_response(ErrorResponse {
                        success: false,
                        message: "Timeout getting orderbook".to_string(),
                    }))
                }
            }
        }
        Err(e) => {
            Ok(json_response(ErrorResponse {
                success: false,
                message: format!("Failed to get orderbook: {}", e),
            }))
        }
    }
}
