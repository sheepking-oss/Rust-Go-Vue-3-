<template>
  <div class="app">
    <header class="app-header">
      <div class="header-left">
        <h1 class="logo">⚡ HFTrader</h1>
        <span class="subtitle">高频量化交易终端</span>
      </div>
      <div class="header-center">
        <div class="symbol-selector">
          <button 
            v-for="symbol in symbols"
            :key="symbol"
            class="symbol-btn"
            :class="{ active: currentSymbol === symbol }"
            @click="selectSymbol(symbol)"
          >
            {{ symbol }}
          </button>
        </div>
      </div>
      <div class="header-right">
        <div class="connection-indicator" :class="connectionStatus">
          <span class="dot"></span>
          <span class="text">{{ connectionText }}</span>
        </div>
        <div class="price-display" v-if="lastPrice > 0">
          <span class="price" :class="priceChangeClass">{{ formatPrice(lastPrice) }}</span>
          <span class="change" :class="priceChangeClass">
            {{ priceChange > 0 ? '+' : '' }}{{ priceChange.toFixed(2) }}%
          </span>
        </div>
      </div>
    </header>

    <main class="app-main">
      <div class="main-grid">
        <div class="panel left-panel">
          <OrderBook />
        </div>

        <div class="panel center-panel">
          <div class="chart-section">
            <DepthChart />
          </div>
          <div class="trades-section">
            <TradeHistory />
          </div>
        </div>

        <div class="panel right-panel">
          <TradePanel />
        </div>
      </div>
    </main>

    <footer class="app-footer">
      <div class="footer-info">
        <span>高频量化交易系统 - Rust撮合引擎 + Go API网关 + Vue3终端</span>
        <span class="version">v1.0.0</span>
      </div>
    </footer>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useMarketStore } from '@/stores/marketStore'
import OrderBook from '@/components/OrderBook.vue'
import DepthChart from '@/components/DepthChart.vue'
import TradeHistory from '@/components/TradeHistory.vue'
import TradePanel from '@/components/TradePanel.vue'

const store = useMarketStore()

const symbols = ref(['BTCUSDT', 'ETHUSDT', 'BNBUSDT', 'SOLUSDT'])
const currentSymbol = computed(() => store.currentSymbol)
const lastPrice = computed(() => store.lastPrice)
const priceChange = computed(() => store.priceChange)
const connectionStatus = computed(() => store.connectionStatus)

const connectionText = computed(() => {
  switch (connectionStatus.value) {
    case 'connected': return '实时连接'
    case 'connecting': return '连接中...'
    default: return '已断开'
  }
})

const priceChangeClass = computed(() => {
  if (priceChange.value > 0) return 'up'
  if (priceChange.value < 0) return 'down'
  return 'neutral'
})

function selectSymbol(symbol: string) {
  store.subscribe(symbol)
}

function formatPrice(price: number): string {
  if (!price) return '0.00'
  if (price >= 1000) {
    return price.toLocaleString('zh-CN', { maximumFractionDigits: 2 })
  }
  return price.toFixed(4)
}

onMounted(() => {
  store.initConnection()
  setTimeout(() => {
    store.subscribe(currentSymbol.value)
  }, 500)
})
</script>

<style scoped lang="scss">
.app {
  min-height: 100vh;
  background: #0d1017;
  display: flex;
  flex-direction: column;
}

.app-header {
  background: #1a1d24;
  border-bottom: 1px solid #2c313a;
  padding: 12px 24px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;

  .header-left {
    display: flex;
    align-items: center;
    gap: 12px;

    .logo {
      margin: 0;
      font-size: 20px;
      font-weight: 700;
      color: #e8eaed;
      letter-spacing: 0.5px;
    }

    .subtitle {
      color: #7b8089;
      font-size: 12px;
      padding-left: 12px;
      border-left: 1px solid #3a3f4b;
    }
  }

  .header-center {
    flex: 1;
    display: flex;
    justify-content: center;

    .symbol-selector {
      display: flex;
      gap: 4px;
      background: #0d1017;
      padding: 4px;
      border-radius: 6px;
    }

    .symbol-btn {
      padding: 8px 16px;
      background: transparent;
      border: none;
      border-radius: 4px;
      color: #7b8089;
      font-size: 13px;
      font-weight: 600;
      cursor: pointer;
      transition: all 0.2s;

      &:hover:not(.active) {
        background: #2c313a;
        color: #a9afbc;
      }

      &.active {
        background: linear-gradient(135deg, #26a69a, #1b7a70);
        color: white;
      }
    }
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 20px;

    .connection-indicator {
      display: flex;
      align-items: center;
      gap: 6px;
      padding: 6px 12px;
      border-radius: 4px;
      font-size: 12px;

      &.connected {
        background: #1a3a2a;

        .dot {
          background: #26a69a;
          animation: pulse 2s infinite;
        }

        .text {
          color: #26a69a;
        }
      }

      &.connecting {
        background: #3a3a1a;

        .dot {
          background: #ffb74d;
          animation: spin 1s infinite linear;
        }

        .text {
          color: #ffb74d;
        }
      }

      &.disconnected {
        background: #3a1a1a;

        .dot {
          background: #ef5350;
        }

        .text {
          color: #ef5350;
        }
      }

      .dot {
        width: 8px;
        height: 8px;
        border-radius: 50%;
      }

      .text {
        font-weight: 500;
      }
    }

    .price-display {
      display: flex;
      align-items: center;
      gap: 8px;
      padding: 6px 16px;
      background: #0d1017;
      border-radius: 4px;

      .price {
        font-size: 18px;
        font-weight: 700;

        &.up {
          color: #26a69a;
        }

        &.down {
          color: #ef5350;
        }

        &.neutral {
          color: #e8eaed;
        }
      }

      .change {
        font-size: 12px;
        font-weight: 600;
        padding: 2px 6px;
        border-radius: 3px;

        &.up {
          background: #1a3a2a;
          color: #26a69a;
        }

        &.down {
          background: #3a1a1a;
          color: #ef5350;
        }

        &.neutral {
          background: #2c313a;
          color: #7b8089;
        }
      }
    }
  }
}

.app-main {
  flex: 1;
  padding: 16px;
  min-height: 0;
}

.main-grid {
  display: grid;
  grid-template-columns: 1fr 2fr 1fr;
  gap: 16px;
  height: calc(100vh - 120px);

  .panel {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .center-panel {
    display: flex;
    flex-direction: column;
    gap: 16px;

    .chart-section {
      flex: 2;
      min-height: 0;
    }

    .trades-section {
      flex: 1;
      min-height: 0;
    }
  }
}

.app-footer {
  background: #1a1d24;
  border-top: 1px solid #2c313a;
  padding: 10px 24px;

  .footer-info {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 11px;
    color: #5a6069;

    .version {
      font-family: 'Courier New', monospace;
    }
  }
}

@keyframes pulse {
  0%, 100% {
    opacity: 1;
    transform: scale(1);
  }
  50% {
    opacity: 0.7;
    transform: scale(1.1);
  }
}

@keyframes spin {
  from {
    transform: rotate(0deg);
  }
  to {
    transform: rotate(360deg);
  }
}
</style>
