export interface PriceLevel {
  price: number
  quantity: number
  total: number
  flashType?: 'add' | 'remove' | 'update' | null
}

export interface OrderBookData {
  symbol: string
  bids: PriceLevel[]
  asks: PriceLevel[]
  lastPrice: number | null
  sequence: number
  timestamp: number
}

export interface Trade {
  id: string
  symbol: string
  price: number
  quantity: number
  timestamp: number
  isBuyerMaker: boolean
  flashType?: 'buy' | 'sell' | null
}

export interface Order {
  id: string
  userId: string
  symbol: string
  side: 'Buy' | 'Sell'
  orderType: 'Limit' | 'Market'
  price: number
  quantity: number
  filledQuantity: number
  status: 'Pending' | 'Open' | 'PartiallyFilled' | 'Filled' | 'Cancelled'
  timestamp: number
}

export interface WebSocketMessage {
  type: 'OrderBookSnapshot' | 'Trade' | 'OrderUpdate' | 'Subscribe' | 'Unsubscribe'
  symbols?: string[]
  data?: OrderBookData | Trade | Order
}

export interface MarketTick {
  price: number
  time: number
}
