#[derive(Debug, Clone)]
pub struct Config {
    pub websocket_port: u16,
    pub api_port: u16,
    pub max_orders_per_symbol: usize,
    pub price_tick: u64,
    pub quantity_step: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            websocket_port: 8080,
            api_port: 8081,
            max_orders_per_symbol: 100000,
            price_tick: 1,
            quantity_step: 1,
        }
    }
}
