<template>
  <div class="depth-chart">
    <div class="chart-header">
      <h3>深度图</h3>
      <div class="chart-controls">
        <span class="current-price" :class="priceChangeClass">
          {{ formatPrice(lastPrice) }}
        </span>
      </div>
    </div>
    <div class="chart-container" ref="chartRef">
      <canvas ref="canvasRef"></canvas>
    </div>
    <div class="chart-legend">
      <div class="legend-item">
        <span class="legend-color bid-color"></span>
        <span>买盘 (Bids)</span>
      </div>
      <div class="legend-item">
        <span class="legend-color ask-color"></span>
        <span>卖盘 (Asks)</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { useMarketStore } from '@/stores/marketStore'
import type { PriceLevel } from '@/types'

const store = useMarketStore()

const canvasRef = ref<HTMLCanvasElement | null>(null)
const chartRef = ref<HTMLDivElement | null>(null)
const animationFrame = ref<number | null>(null)

const bids = computed(() => store.formattedBids)
const asks = computed(() => store.formattedAsks)
const lastPrice = computed(() => store.lastPrice)
const priceChange = computed(() => store.priceChange)

const priceChangeClass = computed(() => {
  if (priceChange.value > 0) return 'up'
  if (priceChange.value < 0) return 'down'
  return 'neutral'
})

interface ChartData {
  bids: { x: number; y: number; price: number }[]
  asks: { x: number; y: number; price: number }[]
  minPrice: number
  maxPrice: number
  maxTotal: number
}

function prepareChartData(): ChartData {
  const bidData = bids.value
  const askData = asks.value
  
  let allPrices: number[] = []
  let maxTotal = 0
  
  const bidPoints: { x: number; y: number; price: number }[] = []
  const askPoints: { x: number; y: number; price: number }[] = []
  
  for (let i = bidData.length - 1; i >= 0; i--) {
    const bid = bidData[i]
    allPrices.push(bid.price)
    maxTotal = Math.max(maxTotal, bid.total)
    bidPoints.push({
      x: bid.price,
      y: bid.total,
      price: bid.price
    })
  }
  
  for (const ask of askData) {
    allPrices.push(ask.price)
    maxTotal = Math.max(maxTotal, ask.total)
    askPoints.push({
      x: ask.price,
      y: ask.total,
      price: ask.price
    })
  }
  
  if (allPrices.length === 0) {
    const basePrice = lastPrice.value || 50000
    allPrices = [basePrice * 0.98, basePrice * 1.02]
  }
  
  const midPrice = lastPrice.value || (allPrices.reduce((a, b) => a + b, 0) / allPrices.length)
  const spread = midPrice * 0.005
  
  return {
    bids: bidPoints,
    asks: askPoints,
    minPrice: midPrice - spread * 5,
    maxPrice: midPrice + spread * 5,
    maxTotal: maxTotal || 100
  }
}

function formatPrice(price: number): string {
  if (!price) return '0.00'
  if (price >= 1000) {
    return price.toLocaleString('zh-CN', { maximumFractionDigits: 2 })
  }
  return price.toFixed(4)
}

function renderChart() {
  const canvas = canvasRef.value
  if (!canvas) return
  
  const ctx = canvas.getContext('2d')
  if (!ctx) return
  
  const chartData = prepareChartData()
  
  const container = chartRef.value
  if (container) {
    canvas.width = container.clientWidth * window.devicePixelRatio
    canvas.height = container.clientHeight * window.devicePixelRatio
    ctx.scale(window.devicePixelRatio, window.devicePixelRatio)
  }
  
  const width = canvas.width / window.devicePixelRatio
  const height = canvas.height / window.devicePixelRatio
  const padding = { top: 20, right: 60, bottom: 40, left: 10 }
  
  const chartWidth = width - padding.left - padding.right
  const chartHeight = height - padding.top - padding.bottom
  
  ctx.fillStyle = '#1a1d24'
  ctx.fillRect(0, 0, width, height)
  
  const priceRange = chartData.maxPrice - chartData.minPrice
  const priceToX = (price: number) => {
    return padding.left + ((price - chartData.minPrice) / priceRange) * chartWidth
  }
  
  const totalToY = (total: number) => {
    return padding.top + chartHeight - (total / chartData.maxTotal) * chartHeight
  }
  
  ctx.strokeStyle = '#2c313a'
  ctx.lineWidth = 0.5
  
  for (let i = 0; i <= 5; i++) {
    const y = padding.top + (chartHeight / 5) * i
    ctx.beginPath()
    ctx.moveTo(padding.left, y)
    ctx.lineTo(width - padding.right, y)
    ctx.stroke()
  }
  
  for (let i = 0; i <= 4; i++) {
    const x = padding.left + (chartWidth / 4) * i
    ctx.beginPath()
    ctx.moveTo(x, padding.top)
    ctx.lineTo(x, height - padding.bottom)
    ctx.stroke()
  }
  
  if (lastPrice.value) {
    const midX = priceToX(lastPrice.value)
    
    ctx.strokeStyle = '#ffb74d'
    ctx.lineWidth = 1
    ctx.setLineDash([5, 5])
    ctx.beginPath()
    ctx.moveTo(midX, padding.top)
    ctx.lineTo(midX, height - padding.bottom)
    ctx.stroke()
    ctx.setLineDash([])
    
    ctx.fillStyle = '#ffb74d'
    ctx.font = '11px monospace'
    ctx.textAlign = 'center'
    ctx.fillText(formatPrice(lastPrice.value), midX, padding.top - 5)
  }
  
  if (chartData.bids.length > 1) {
    ctx.beginPath()
    ctx.moveTo(priceToX(chartData.bids[0].x), height - padding.bottom)
    
    for (const point of chartData.bids) {
      const x = priceToX(point.x)
      const y = totalToY(point.y)
      ctx.lineTo(x, y)
    }
    
    const lastBid = chartData.bids[chartData.bids.length - 1]
    ctx.lineTo(priceToX(lastBid.x), height - padding.bottom)
    ctx.closePath()
    
    const gradient = ctx.createLinearGradient(0, padding.top, 0, height - padding.bottom)
    gradient.addColorStop(0, 'rgba(38, 166, 154, 0.3)')
    gradient.addColorStop(1, 'rgba(38, 166, 154, 0.05)')
    ctx.fillStyle = gradient
    ctx.fill()
    
    ctx.beginPath()
    for (let i = 0; i < chartData.bids.length; i++) {
      const point = chartData.bids[i]
      const x = priceToX(point.x)
      const y = totalToY(point.y)
      if (i === 0) {
        ctx.moveTo(x, y)
      } else {
        ctx.lineTo(x, y)
      }
    }
    ctx.strokeStyle = '#26a69a'
    ctx.lineWidth = 2
    ctx.stroke()
  }
  
  if (chartData.asks.length > 1) {
    ctx.beginPath()
    ctx.moveTo(priceToX(chartData.asks[0].x), height - padding.bottom)
    
    for (const point of chartData.asks) {
      const x = priceToX(point.x)
      const y = totalToY(point.y)
      ctx.lineTo(x, y)
    }
    
    const lastAsk = chartData.asks[chartData.asks.length - 1]
    ctx.lineTo(priceToX(lastAsk.x), height - padding.bottom)
    ctx.closePath()
    
    const gradient = ctx.createLinearGradient(0, padding.top, 0, height - padding.bottom)
    gradient.addColorStop(0, 'rgba(239, 83, 80, 0.3)')
    gradient.addColorStop(1, 'rgba(239, 83, 80, 0.05)')
    ctx.fillStyle = gradient
    ctx.fill()
    
    ctx.beginPath()
    for (let i = 0; i < chartData.asks.length; i++) {
      const point = chartData.asks[i]
      const x = priceToX(point.x)
      const y = totalToY(point.y)
      if (i === 0) {
        ctx.moveTo(x, y)
      } else {
        ctx.lineTo(x, y)
      }
    }
    ctx.strokeStyle = '#ef5350'
    ctx.lineWidth = 2
    ctx.stroke()
  }
  
  ctx.fillStyle = '#7b8089'
  ctx.font = '10px monospace'
  ctx.textAlign = 'right'
  
  for (let i = 0; i <= 5; i++) {
    const y = padding.top + (chartHeight / 5) * i
    const value = chartData.maxTotal * (1 - i / 5)
    const label = value >= 1000 ? (value / 1000).toFixed(1) + 'K' : value.toFixed(0)
    ctx.fillText(label, width - 5, y + 3)
  }
}

function animate() {
  renderChart()
  animationFrame.value = requestAnimationFrame(animate)
}

watch([bids, asks, lastPrice], () => {
  renderChart()
})

onMounted(() => {
  nextTick(() => {
    animate()
  })
})

onUnmounted(() => {
  if (animationFrame.value) {
    cancelAnimationFrame(animationFrame.value)
  }
})
</script>

<style scoped lang="scss">
.depth-chart {
  background: #1a1d24;
  border-radius: 8px;
  padding: 16px;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.chart-header {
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

  .current-price {
    font-size: 16px;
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
}

.chart-container {
  flex: 1;
  min-height: 0;
  position: relative;
}

canvas {
  width: 100%;
  height: 100%;
  display: block;
}

.chart-legend {
  display: flex;
  gap: 20px;
  margin-top: 10px;
  font-size: 11px;
  color: #7b8089;

  .legend-item {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .legend-color {
    width: 12px;
    height: 12px;
    border-radius: 2px;

    &.bid-color {
      background: rgba(38, 166, 154, 0.5);
      border: 1px solid #26a69a;
    }

    &.ask-color {
      background: rgba(239, 83, 80, 0.5);
      border: 1px solid #ef5350;
    }
  }
}
</style>
