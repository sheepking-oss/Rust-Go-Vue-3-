<template>
  <div class="trade-panel">
    <div class="panel-header">
      <h3>交易面板</h3>
      <div class="login-status" v-if="isLoggedIn">
        <span class="user">{{ username }}</span>
        <button class="logout-btn" @click="handleLogout">退出</button>
      </div>
    </div>

    <div class="login-form" v-if="!isLoggedIn">
      <div class="form-group">
        <label>用户名</label>
        <input 
          v-model="loginForm.username" 
          type="text" 
          placeholder="请输入用户名"
          @keyup.enter="handleLogin"
        />
      </div>
      <div class="form-group">
        <label>密码</label>
        <input 
          v-model="loginForm.password" 
          type="password" 
          placeholder="请输入密码"
          @keyup.enter="handleLogin"
        />
      </div>
      <button 
        class="login-button"
        :class="{ 'loading': loginLoading }"
        @click="handleLogin"
        :disabled="loginLoading"
      >
        {{ loginLoading ? '登录中...' : '登录' }}
      </button>
      <div class="login-hint">
        提示: 输入任意用户名即可登录演示
      </div>
    </div>

    <div class="trade-form" v-else>
      <div class="side-tabs">
        <button 
          class="tab-btn buy-tab"
          :class="{ active: orderForm.side === 'BUY' }"
          @click="orderForm.side = 'BUY'"
        >
          买入
        </button>
        <button 
          class="tab-btn sell-tab"
          :class="{ active: orderForm.side === 'SELL' }"
          @click="orderForm.side = 'SELL'"
        >
          卖出
        </button>
      </div>

      <div class="form-section">
        <div class="form-row">
          <label>订单类型</label>
          <select v-model="orderForm.orderType" class="form-select">
            <option value="LIMIT">限价单 (Limit)</option>
            <option value="MARKET">市价单 (Market)</option>
          </select>
        </div>

        <div class="form-row" v-if="orderForm.orderType === 'LIMIT'">
          <label>价格</label>
          <div class="input-with-buttons">
            <button class="step-btn" @click="adjustPrice(-1)">-</button>
            <input 
              v-model.number="orderForm.price" 
              type="number" 
              step="0.01"
              min="0"
              placeholder="输入价格"
            />
            <button class="step-btn" @click="adjustPrice(1)">+</button>
          </div>
        </div>

        <div class="form-row">
          <label>数量</label>
          <div class="input-with-buttons">
            <button class="step-btn" @click="adjustQuantity(-100)">-</button>
            <input 
              v-model.number="orderForm.quantity" 
              type="number" 
              step="1"
              min="1"
              placeholder="输入数量"
            />
            <button class="step-btn" @click="adjustQuantity(100)">+</button>
          </div>
        </div>

        <div class="quick-quantity">
          <button 
            v-for="pct in [25, 50, 75, 100]"
            :key="pct"
            class="pct-btn"
            @click="setQuantityPercent(pct)"
          >
            {{ pct }}%
          </button>
        </div>

        <div class="order-summary">
          <div class="summary-row">
            <span class="label">交易对</span>
            <span class="value">{{ currentSymbol }}</span>
          </div>
          <div class="summary-row" v-if="orderForm.orderType === 'LIMIT'">
            <span class="label">预估总额</span>
            <span class="value">{{ formatAmount(orderForm.price * orderForm.quantity) }}</span>
          </div>
        </div>

        <button 
          class="submit-order-btn"
          :class="orderForm.side === 'BUY' ? 'buy' : 'sell'"
          :disabled="submitLoading || !canSubmit"
          @click="handleSubmitOrder"
        >
          {{ submitLoading ? '提交中...' : (orderForm.side === 'BUY' ? '确认买入' : '确认卖出') }}
        </button>
      </div>

      <div class="order-message" :class="orderMessage.type" v-if="orderMessage.text">
        {{ orderMessage.text }}
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, watch } from 'vue'
import { useApi } from '@/composables/useApi'
import { useMarketStore } from '@/stores/marketStore'

const { token, login, logout, placeOrder, initFromStorage } = useApi()
const store = useMarketStore()

const isLoggedIn = ref(false)
const username = ref('')
const loginLoading = ref(false)
const submitLoading = ref(false)

const loginForm = reactive({
  username: '',
  password: ''
})

const orderForm = reactive({
  side: 'BUY' as 'BUY' | 'SELL',
  orderType: 'LIMIT' as 'LIMIT' | 'MARKET',
  price: 0,
  quantity: 100
})

const orderMessage = reactive({
  type: '',
  text: ''
})

const currentSymbol = computed(() => store.currentSymbol)
const lastPrice = computed(() => store.lastPrice)

watch(lastPrice, (price) => {
  if (price && orderForm.price === 0) {
    orderForm.price = price
  }
}, { immediate: true })

const canSubmit = computed(() => {
  if (orderForm.orderType === 'LIMIT' && orderForm.price <= 0) return false
  if (orderForm.quantity <= 0) return false
  return true
})

watch([orderForm.side, orderForm.price, orderForm.quantity], () => {
  orderMessage.text = ''
  orderMessage.type = ''
})

function formatAmount(amount: number): string {
  if (!amount || isNaN(amount)) return '0.00'
  if (amount >= 1000000) {
    return (amount / 1000000).toFixed(2) + 'M'
  }
  if (amount >= 1000) {
    return (amount / 1000).toFixed(2) + 'K'
  }
  return amount.toFixed(2)
}

function adjustPrice(delta: number) {
  const tick = orderForm.price >= 1000 ? 10 : 0.1
  orderForm.price = Math.max(0.01, orderForm.price + delta * tick)
}

function adjustQuantity(delta: number) {
  orderForm.quantity = Math.max(1, orderForm.quantity + delta)
}

function setQuantityPercent(pct: number) {
  const baseQty = 10000
  orderForm.quantity = Math.floor(baseQty * pct / 100)
}

async function handleLogin() {
  if (!loginForm.username.trim()) {
    orderMessage.type = 'error'
    orderMessage.text = '请输入用户名'
    return
  }

  loginLoading.value = true
  const result = await login(loginForm.username, loginForm.password || 'demo')
  loginLoading.value = false

  if (result.success) {
    isLoggedIn.value = true
    username.value = loginForm.username
    orderMessage.type = 'success'
    orderMessage.text = '登录成功'
    setTimeout(() => { orderMessage.text = '' }, 2000)
  } else {
    orderMessage.type = 'error'
    orderMessage.text = result.message
  }
}

function handleLogout() {
  logout()
  isLoggedIn.value = false
  username.value = ''
  loginForm.username = ''
  loginForm.password = ''
}

async function handleSubmitOrder() {
  if (!canSubmit.value) return

  submitLoading.value = true
  orderMessage.text = ''

  try {
    const result = await placeOrder(
      currentSymbol.value,
      orderForm.side,
      orderForm.orderType,
      orderForm.quantity,
      orderForm.orderType === 'LIMIT' ? orderForm.price : undefined
    )

    if (result.success) {
      orderMessage.type = 'success'
      orderMessage.text = `订单已提交: ${result.order_id?.substring(0, 8)}...`
      setTimeout(() => { orderMessage.text = '' }, 3000)
    } else {
      orderMessage.type = 'error'
      orderMessage.text = result.message
    }
  } catch (error) {
    orderMessage.type = 'error'
    orderMessage.text = '提交订单失败'
  } finally {
    submitLoading.value = false
  }
}

initFromStorage()
if (token.value) {
  isLoggedIn.value = true
}
</script>

<style scoped lang="scss">
.trade-panel {
  background: #1a1d24;
  border-radius: 8px;
  padding: 16px;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;

  h3 {
    margin: 0;
    color: #e8eaed;
    font-size: 14px;
    font-weight: 600;
  }

  .login-status {
    display: flex;
    align-items: center;
    gap: 8px;

    .user {
      color: #26a69a;
      font-size: 12px;
      font-weight: 600;
    }

    .logout-btn {
      background: transparent;
      border: 1px solid #3a3f4b;
      color: #7b8089;
      padding: 4px 8px;
      border-radius: 4px;
      font-size: 11px;
      cursor: pointer;
      transition: all 0.2s;

      &:hover {
        background: #2c313a;
        color: #e8eaed;
      }
    }
  }
}

.login-form {
  display: flex;
  flex-direction: column;
  gap: 12px;

  .form-group {
    display: flex;
    flex-direction: column;
    gap: 6px;

    label {
      color: #7b8089;
      font-size: 12px;
    }

    input {
      background: #0d1017;
      border: 1px solid #2c313a;
      border-radius: 4px;
      padding: 10px 12px;
      color: #e8eaed;
      font-size: 13px;
      outline: none;
      transition: border-color 0.2s;

      &:focus {
        border-color: #26a69a;
      }

      &::placeholder {
        color: #4a505b;
      }
    }
  }

  .login-button {
    background: linear-gradient(135deg, #26a69a, #1b7a70);
    border: none;
    border-radius: 4px;
    padding: 12px;
    color: white;
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.2s;
    margin-top: 8px;

    &:hover:not(:disabled) {
      transform: translateY(-1px);
      box-shadow: 0 4px 12px rgba(38, 166, 154, 0.3);
    }

    &:disabled {
      opacity: 0.6;
      cursor: not-allowed;
    }
  }

  .login-hint {
    color: #5a6069;
    font-size: 11px;
    text-align: center;
    margin-top: 8px;
  }
}

.trade-form {
  display: flex;
  flex-direction: column;
  gap: 12px;
  flex: 1;
}

.side-tabs {
  display: flex;
  gap: 4px;
  margin-bottom: 4px;

  .tab-btn {
    flex: 1;
    padding: 10px;
    border: none;
    border-radius: 4px;
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.2s;

    &.buy-tab {
      background: #1a3a2a;
      color: #26a69a;

      &.active {
        background: linear-gradient(135deg, #26a69a, #1b7a70);
        color: white;
      }
    }

    &.sell-tab {
      background: #3a1a1a;
      color: #ef5350;

      &.active {
        background: linear-gradient(135deg, #ef5350, #c62828);
        color: white;
      }
    }
  }
}

.form-section {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.form-row {
  display: flex;
  flex-direction: column;
  gap: 6px;

  label {
    color: #7b8089;
    font-size: 12px;
  }

  .form-select {
    background: #0d1017;
    border: 1px solid #2c313a;
    border-radius: 4px;
    padding: 10px 12px;
    color: #e8eaed;
    font-size: 13px;
    outline: none;
    cursor: pointer;

    &:focus {
      border-color: #26a69a;
    }
  }

  .input-with-buttons {
    display: flex;
    gap: 4px;

    input {
      flex: 1;
      background: #0d1017;
      border: 1px solid #2c313a;
      border-radius: 4px;
      padding: 10px 12px;
      color: #e8eaed;
      font-size: 13px;
      outline: none;
      text-align: right;

      &:focus {
        border-color: #26a69a;
      }

      &::placeholder {
        color: #4a505b;
      }

      &::-webkit-inner-spin-button,
      &::-webkit-outer-spin-button {
        -webkit-appearance: none;
        margin: 0;
      }
    }

    .step-btn {
      width: 36px;
      background: #2c313a;
      border: 1px solid #3a3f4b;
      border-radius: 4px;
      color: #a9afbc;
      font-size: 16px;
      cursor: pointer;
      transition: all 0.2s;

      &:hover {
        background: #3a3f4b;
        color: #e8eaed;
      }
    }
  }
}

.quick-quantity {
  display: flex;
  gap: 4px;

  .pct-btn {
    flex: 1;
    padding: 6px;
    background: #2c313a;
    border: 1px solid #3a3f4b;
    border-radius: 4px;
    color: #7b8089;
    font-size: 11px;
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      background: #3a3f4b;
      color: #e8eaed;
    }
  }
}

.order-summary {
  background: #0d1017;
  border-radius: 4px;
  padding: 12px;
  margin-top: 4px;

  .summary-row {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    margin-bottom: 6px;

    &:last-child {
      margin-bottom: 0;
    }

    .label {
      color: #7b8089;
    }

    .value {
      color: #e8eaed;
      font-weight: 600;
    }
  }
}

.submit-order-btn {
  padding: 14px;
  border: none;
  border-radius: 4px;
  font-size: 14px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s;
  margin-top: 4px;

  &.buy {
    background: linear-gradient(135deg, #26a69a, #1b7a70);
    color: white;

    &:hover:not(:disabled) {
      transform: translateY(-1px);
      box-shadow: 0 4px 12px rgba(38, 166, 154, 0.4);
    }
  }

  &.sell {
    background: linear-gradient(135deg, #ef5350, #c62828);
    color: white;

    &:hover:not(:disabled) {
      transform: translateY(-1px);
      box-shadow: 0 4px 12px rgba(239, 83, 80, 0.4);
    }
  }

  &:disabled {
    opacity: 0.5;
    cursor: not-allowed;
    transform: none !important;
    box-shadow: none !important;
  }
}

.order-message {
  padding: 10px 12px;
  border-radius: 4px;
  font-size: 12px;
  text-align: center;

  &.success {
    background: #1a3a2a;
    color: #26a69a;
    border: 1px solid #26a69a;
  }

  &.error {
    background: #3a1a1a;
    color: #ef5350;
    border: 1px solid #ef5350;
  }
}
</style>
