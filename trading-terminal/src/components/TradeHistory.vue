<template>
  <div class="trade-history">
    <div class="history-header">
      <h3>成交记录</h3>
      <div class="header-right">
        <span class="trade-count">{{ trades.length }} 笔成交</span>
      </div>
    </div>

    <div class="history-table-header">
      <span class="col-time">时间</span>
      <span class="col-price">价格</span>
      <span class="col-qty">数量</span>
    </div>

    <div class="history-rows" ref="rowsContainer">
      <div
        v-for="(trade, index) in displayTrades"
        :key="`${trade.id}-${index}`"
        class="history-row"
        :class="{
          'flash-buy': trade.flashType === 'buy',
          'flash-sell': trade.flashType === 'sell'
        }"
      >
        <span class="col-time">{{ formatTime(trade.timestamp) }}</span>
        <span class="col-price" :class="getTradeClass(trade)">
          {{ formatPrice(trade.price) }}
        </span>
        <span class="col-qty">{{ formatQuantity(trade.quantity) }}</span>
      </div>

      <div class="empty-state" v-if="trades.length === 0">
        <span>暂无成交记录</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, watch, ref, nextTick } from 'vue'
import { useMarketStore } from '@/stores/marketStore'
import type { Trade } from '@/types'

const store = useMarketStore()
const rowsContainer = ref<HTMLDivElement | null>(null)

const trades = computed(() => store.trades)

const displayTrades = computed(() => {
  return trades.value.slice(0, 30)
})

watch(trades, (newTrades, oldTrades) => {
  if (newTrades.length > oldTrades.length && rowsContainer.value) {
    nextTick(() => {
      if (rowsContainer.value) {
        rowsContainer.value.scrollTop = 0
      }
    })
  }
})

function getTradeClass(trade: Trade): string {
  return trade.isBuyerMaker ? 'ask' : 'bid'
}

function formatTime(timestamp: number): string {
  if (!timestamp) return '--:--:--'
  const date = new Date(timestamp)
  const hours = date.getHours().toString().padStart(2, '0')
  const minutes = date.getMinutes().toString().padStart(2, '0')
  const seconds = date.getSeconds().toString().padStart(2, '0')
  const ms = date.getMilliseconds().toString().padStart(3, '0')
  return `${hours}:${minutes}:${seconds}.${ms}`
}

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
</script>

<style scoped lang="scss">
.trade-history {
  background: #1a1d24;
  border-radius: 8px;
  padding: 16px;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.history-header {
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

  .trade-count {
    color: #7b8089;
    font-size: 11px;
  }
}

.history-table-header {
  display: grid;
  grid-template-columns: 2fr 1.5fr 1fr;
  padding: 4px 8px;
  font-size: 11px;
  color: #7b8089;
  border-bottom: 1px solid #2c313a;
  margin-bottom: 4px;

  .col-price, .col-qty {
    text-align: right;
  }
}

.history-rows {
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

.history-row {
  display: grid;
  grid-template-columns: 2fr 1.5fr 1fr;
  padding: 4px 8px;
  font-size: 12px;
  transition: all 0.2s ease;
  cursor: default;

  &:hover {
    background: #2c313a;
  }

  .col-time {
    color: #7b8089;
    font-family: 'Courier New', monospace;
  }

  .col-price {
    text-align: right;
    font-weight: 600;

    &.bid {
      color: #26a69a;
    }

    &.ask {
      color: #ef5350;
    }
  }

  .col-qty {
    text-align: right;
    color: #a9afbc;
  }
}

.empty-state {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: #5a6069;
  font-size: 12px;
}

.flash-buy {
  animation: flashBuy 0.5s ease-out;
}

.flash-sell {
  animation: flashSell 0.5s ease-out;
}

@keyframes flashBuy {
  0% {
    background-color: rgba(38, 166, 154, 0.3);
    transform: scale(1.02);
  }
  100% {
    background-color: transparent;
    transform: scale(1);
  }
}

@keyframes flashSell {
  0% {
    background-color: rgba(239, 83, 80, 0.3);
    transform: scale(1.02);
  }
  100% {
    background-color: transparent;
    transform: scale(1);
  }
}
</style>
