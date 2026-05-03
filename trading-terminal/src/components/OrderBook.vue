<template>
  <div class="order-book">
    <div class="order-book-header">
      <h3>订单簿</h3>
      <div class="header-info">
        <span class="symbol">{{ currentSymbol }}</span>
        <span 
          class="connection-status"
          :class="connectionStatus"
        >
          {{ connectionStatus === 'connected' ? '已连接' : 
             connectionStatus === 'connecting' ? '连接中...' : '已断开' }}
        </span>
      </div>
    </div>

    <div class="price-header">
      <span>价格</span>
      <span>数量</span>
      <span>总额</span>
    </div>

    <div class="asks-container" ref="asksContainer">
      <div
        v-for="(ask, index) in formattedAsks"
        :key="`ask-${ask.price}-${index}`"
        class="price-row ask-row"
        :class="{
          'flash-add': ask.flashType === 'add',
          'flash-update': ask.flashType === 'update',
          'flash-remove': ask.flashType === 'remove'
        }"
      >
        <div class="visual-bar" :style="{ width: getBarWidth(ask.total) + '%' }"></div>
        <span class="price ask">{{ formatPrice(ask.price) }}</span>
        <span class="quantity">{{ formatQuantity(ask.quantity) }}</span>
        <span class="total">{{ formatQuantity(ask.total) }}</span>
      </div>
    </div>

    <div class="spread-section">
      <div class="spread-line">
        <span class="last-price" :class="priceChangeClass">
          {{ formatPrice(lastPrice) }}
        </span>
        <span class="spread-info">
          价差: {{ formatPrice(spread) }} ({{ spreadPercent.toFixed(4) }}%)
        </span>
      </div>
    </div>

    <div class="bids-container">
      <div
        v-for="(bid, index) in formattedBids"
        :key="`bid-${bid.price}-${index}`"
        class="price-row bid-row"
        :class="{
          'flash-add': bid.flashType === 'add',
          'flash-update': bid.flashType === 'update',
          'flash-remove': bid.flashType === 'remove'
        }"
      >
        <div class="visual-bar" :style="{ width: getBarWidth(bid.total) + '%' }"></div>
        <span class="price bid">{{ formatPrice(bid.price) }}</span>
        <span class="quantity">{{ formatQuantity(bid.quantity) }}</span>
        <span class="total">{{ formatQuantity(bid.total) }}</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { useMarketStore } from '@/stores/marketStore'

const store = useMarketStore()

const currentSymbol = computed(() => store.currentSymbol)
const formattedAsks = computed(() => store.formattedAsks)
const formattedBids = computed(() => store.formattedBids)
const maxTotal = computed(() => store.maxTotal)
const lastPrice = computed(() => store.lastPrice)
const spread = computed(() => store.spread)
const spreadPercent = computed(() => store.spreadPercent)
const priceChange = computed(() => store.priceChange)
const connectionStatus = computed(() => store.connectionStatus)

const priceChangeClass = computed(() => {
  if (priceChange.value > 0) return 'up'
  if (priceChange.value < 0) return 'down'
  return 'neutral'
})

function formatPrice(price: number): string {
  if (!price) return '0.00'
  if (price >= 1000) {
    return price.toLocaleString('zh-CN', { maximumFractionDigits: 2 })
  }
  return price.toFixed(4)
}

function formatQuantity(qty: number): string {
  if (!qty) return '0'
  if (qty >= 1000) {
    return (qty / 1000).toFixed(3) + 'K'
  }
  return qty.toString()
}

function getBarWidth(total: number): number {
  if (maxTotal.value === 0) return 0
  return Math.min((total / maxTotal.value) * 100, 100)
}
</script>

<style scoped lang="scss">
.order-book {
  background: #1a1d24;
  border-radius: 8px;
  padding: 16px;
  font-family: 'Courier New', monospace;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.order-book-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 12px;

  h3 {
    margin: 0;
    color: #e8eaed;
    font-size: 14px;
    font-weight: 600;
  }

  .header-info {
    display: flex;
    gap: 12px;
    align-items: center;
  }

  .symbol {
    color: #e8eaed;
    font-weight: 600;
    font-size: 13px;
  }

  .connection-status {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 4px;

    &.connected {
      background: #1a3a2a;
      color: #26a69a;
    }

    &.connecting {
      background: #3a3a1a;
      color: #ffb74d;
    }

    &.disconnected {
      background: #3a1a1a;
      color: #ef5350;
    }
  }
}

.price-header {
  display: grid;
  grid-template-columns: 1fr 1fr 1fr;
  padding: 4px 8px;
  font-size: 11px;
  color: #7b8089;
  border-bottom: 1px solid #2c313a;
  margin-bottom: 4px;
}

.asks-container {
  flex: 1;
  overflow-y: auto;
  display: flex;
  flex-direction: column-reverse;
  min-height: 0;

  &::-webkit-scrollbar {
    width: 4px;
  }

  &::-webkit-scrollbar-track {
    background: #1a1d24;
  }

  &::-webkit-scrollbar-thumb {
    background: #3a3f4b;
    border-radius: 2px;
  }
}

.bids-container {
  flex: 1;
  overflow-y: auto;
  min-height: 0;

  &::-webkit-scrollbar {
    width: 4px;
  }

  &::-webkit-scrollbar-track {
    background: #1a1d24;
  }

  &::-webkit-scrollbar-thumb {
    background: #3a3f4b;
    border-radius: 2px;
  }
}

.price-row {
  display: grid;
  grid-template-columns: 1fr 1fr 1fr;
  padding: 3px 8px;
  font-size: 12px;
  position: relative;
  transition: all 0.2s ease;

  .visual-bar {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    opacity: 0.15;
    transition: width 0.3s ease;
    pointer-events: none;
  }

  span {
    position: relative;
    z-index: 1;
  }

  .price {
    font-weight: 600;
  }

  .ask {
    color: #ef5350;
  }

  .bid {
    color: #26a69a;
  }

  .quantity, .total {
    color: #a9afbc;
    text-align: right;
  }
}

.ask-row {
  .visual-bar {
    background: linear-gradient(to left, #ef5350, transparent);
  }
}

.bid-row {
  .visual-bar {
    background: linear-gradient(to right, #26a69a, transparent);
    left: 0;
    right: auto;
  }
}

.spread-section {
  padding: 12px 8px;
  border-top: 1px solid #2c313a;
  border-bottom: 1px solid #2c313a;
  margin: 4px 0;

  .spread-line {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .last-price {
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

  .spread-info {
    font-size: 11px;
    color: #7b8089;
  }
}

.flash-add {
  animation: flashAdd 0.3s ease-out;
}

.flash-update {
  animation: flashUpdate 0.2s ease-out;
}

.flash-remove {
  animation: flashRemove 0.3s ease-out;
}

@keyframes flashAdd {
  0% {
    background-color: rgba(38, 166, 154, 0.3);
    transform: translateX(-5px);
  }
  100% {
    background-color: transparent;
    transform: translateX(0);
  }
}

@keyframes flashUpdate {
  0% {
    background-color: rgba(255, 183, 77, 0.3);
  }
  50% {
    background-color: rgba(255, 183, 77, 0.2);
  }
  100% {
    background-color: transparent;
  }
}

@keyframes flashRemove {
  0% {
    background-color: rgba(239, 83, 80, 0.3);
    transform: translateX(5px);
    opacity: 1;
  }
  100% {
    background-color: transparent;
    transform: translateX(0);
    opacity: 0.5;
  }
}
</style>
