import { defineStore } from 'pinia'
import { ref, computed, watch } from 'vue'
import type { OrderBookData, PriceLevel, Trade, MarketTick } from '@/types'
import { useWebSocket } from '@/composables/useWebSocket'

const DEPTH = 15

export const useMarketStore = defineStore('market', () => {
  const currentSymbol = ref('BTCUSDT')
  const orderBook = ref<OrderBookData | null>(null)
  const trades = ref<Trade[]>([])
  const marketTicks = ref<MarketTick[]>([])
  const lastPrice = ref<number>(0)
  const priceChange = ref<number>(0)
  const isConnected = ref(false)
  const connectionStatus = ref<'disconnected' | 'connecting' | 'connected'>('disconnected')

  const { 
    connect, 
    disconnect, 
    sendMessage,
    onMessage,
    isConnected: wsConnected,
    status: wsStatus
  } = useWebSocket()

  const formattedBids = computed((): PriceLevel[] => {
    if (!orderBook.value?.bids.length) return []
    
    let total = 0
    const maxTotal = orderBook.value.bids.reduce((sum, level) => sum + level.quantity, 0)
    
    return orderBook.value.bids.slice(0, DEPTH).map(level => {
      total += level.quantity
      return {
        price: level.price,
        quantity: level.quantity,
        total: total,
        flashType: level.flashType
      }
    })
  })

  const formattedAsks = computed((): PriceLevel[] => {
    if (!orderBook.value?.asks.length) return []
    
    let total = 0
    const asks = [...orderBook.value.asks].slice(0, DEPTH)
    
    return asks.reverse().map(level => {
      total += level.quantity
      return {
        price: level.price,
        quantity: level.quantity,
        total: total,
        flashType: level.flashType
      }
    })
  })

  const maxTotal = computed(() => {
    const bidTotal = formattedBids.value.length > 0 ? formattedBids.value[formattedBids.value.length - 1].total : 0
    const askTotal = formattedAsks.value.length > 0 ? formattedAsks.value[formattedAsks.value.length - 1].total : 0
    return Math.max(bidTotal, askTotal)
  })

  const spread = computed(() => {
    if (!orderBook.value) return 0
    const bestBid = orderBook.value.bids[0]?.price || 0
    const bestAsk = orderBook.value.asks[0]?.price || 0
    return bestAsk > 0 && bestBid > 0 ? bestAsk - bestBid : 0
  })

  const spreadPercent = computed(() => {
    if (spread.value === 0 || lastPrice.value === 0) return 0
    return (spread.value / lastPrice.value) * 100
  })

  watch(wsConnected, (val) => {
    isConnected.value = val
  })

  watch(wsStatus, (val) => {
    connectionStatus.value = val
  })

  function initConnection() {
    connect('/ws')
    
    onMessage((data) => {
      handleMessage(data)
    })
  }

  function subscribe(symbol: string) {
    currentSymbol.value = symbol
    sendMessage({
      type: 'Subscribe',
      symbols: [symbol]
    })
  }

  function handleMessage(message: any) {
    try {
      const msg = typeof message === 'string' ? JSON.parse(message) : message
      
      switch (msg.type) {
        case 'OrderBookSnapshot':
          updateOrderBook(msg)
          break
        case 'Trade':
          addTrade(msg)
          break
        case 'OrderUpdate':
          // Handle order updates if needed
          break
      }
    } catch (e) {
      console.error('Failed to parse message:', e)
    }
  }

  function updateOrderBook(data: OrderBookData) {
    const prevBook = orderBook.value
    
    if (prevBook) {
      data.bids = detectChanges(prevBook.bids, data.bids)
      data.asks = detectChanges(prevBook.asks, data.asks)
    } else {
      data.bids = data.bids.map(b => ({ ...b, flashType: null }))
      data.asks = data.asks.map(a => ({ ...a, flashType: null }))
    }
    
    orderBook.value = data
    
    if (data.lastPrice !== null && data.lastPrice !== undefined) {
      const oldPrice = lastPrice.value
      lastPrice.value = data.lastPrice
      
      if (oldPrice > 0) {
        priceChange.value = ((data.lastPrice - oldPrice) / oldPrice) * 100
      }
      
      marketTicks.value.push({
        price: data.lastPrice,
        time: Date.now()
      })
      
      if (marketTicks.value.length > 100) {
        marketTicks.value.shift()
      }
    }
    
    setTimeout(() => {
      if (orderBook.value) {
        orderBook.value.bids = orderBook.value.bids.map(b => ({ ...b, flashType: null }))
        orderBook.value.asks = orderBook.value.asks.map(a => ({ ...a, flashType: null }))
      }
    }, 200)
  }

  function detectChanges(
    oldLevels: PriceLevel[], 
    newLevels: PriceLevel[]
  ): PriceLevel[] {
    const oldMap = new Map(oldLevels.map(l => [l.price, l.quantity]))
    
    return newLevels.map(newLevel => {
      const oldQty = oldMap.get(newLevel.price)
      
      if (oldQty === undefined) {
        return { ...newLevel, flashType: 'add' as const }
      } else if (oldQty !== newLevel.quantity) {
        return { ...newLevel, flashType: 'update' as const }
      }
      
      return { ...newLevel, flashType: null }
    })
  }

  function addTrade(trade: Trade) {
    const enrichedTrade: Trade = {
      ...trade,
      flashType: trade.isBuyerMaker ? 'sell' : 'buy'
    }
    
    trades.value.unshift(enrichedTrade)
    
    if (trades.value.length > 50) {
      trades.value.pop()
    }
    
    setTimeout(() => {
      const index = trades.value.findIndex(t => t.id === trade.id)
      if (index !== -1) {
        trades.value[index].flashType = null
      }
    }, 500)
  }

  return {
    currentSymbol,
    orderBook,
    trades,
    marketTicks,
    lastPrice,
    priceChange,
    isConnected,
    connectionStatus,
    formattedBids,
    formattedAsks,
    maxTotal,
    spread,
    spreadPercent,
    initConnection,
    subscribe
  }
})
