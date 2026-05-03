import { ref } from 'vue'
import axios from 'axios'

const API_BASE = '/api/v1'

export interface LoginResponse {
  success: boolean
  message: string
  token?: string
}

export interface OrderResponse {
  success: boolean
  order_id?: string
  message: string
}

export interface OrderBookResponse {
  success: boolean
  symbol: string
  bids: [number, number][]
  asks: [number, number][]
  last_price: number | null
  sequence: number
}

const token = ref<string | null>(null)

const api = axios.create({
  baseURL: API_BASE,
  timeout: 10000
})

api.interceptors.request.use((config) => {
  if (token.value) {
    config.headers.Authorization = `Bearer ${token.value}`
  }
  return config
})

export function useApi() {
  
  async function login(username: string, password: string): Promise<LoginResponse> {
    try {
      const response = await api.post<LoginResponse>('/login', {
        username,
        password
      })
      
      if (response.data.token) {
        token.value = response.data.token
        localStorage.setItem('auth_token', response.data.token)
      }
      
      return response.data
    } catch (error: any) {
      return {
        success: false,
        message: error.response?.data?.message || 'Login failed'
      }
    }
  }

  function logout(): void {
    token.value = null
    localStorage.removeItem('auth_token')
  }

  async function placeOrder(
    symbol: string,
    side: 'BUY' | 'SELL',
    orderType: 'LIMIT' | 'MARKET',
    quantity: number,
    price?: number
  ): Promise<OrderResponse> {
    try {
      const payload: any = {
        symbol,
        side,
        order_type: orderType,
        quantity
      }
      
      if (orderType === 'LIMIT' && price) {
        payload.price = price
      }
      
      const response = await api.post<OrderResponse>('/orders', payload)
      return response.data
    } catch (error: any) {
      return {
        success: false,
        message: error.response?.data?.message || 'Failed to place order'
      }
    }
  }

  async function cancelOrder(symbol: string, orderId: string): Promise<OrderResponse> {
    try {
      const response = await api.delete<OrderResponse>(`/orders/${symbol}/${orderId}`)
      return response.data
    } catch (error: any) {
      return {
        success: false,
        message: error.response?.data?.message || 'Failed to cancel order'
      }
    }
  }

  async function getOrderBook(symbol: string): Promise<OrderBookResponse | null> {
    try {
      const response = await api.get<OrderBookResponse>(`/orderbook/${symbol}`)
      return response.data
    } catch (error) {
      console.error('Failed to get orderbook:', error)
      return null
    }
  }

  async function healthCheck(): Promise<boolean> {
    try {
      const response = await api.get('/health')
      return response.data?.status === 'ok'
    } catch {
      return false
    }
  }

  function initFromStorage(): void {
    const savedToken = localStorage.getItem('auth_token')
    if (savedToken) {
      token.value = savedToken
    }
  }

  return {
    token,
    login,
    logout,
    placeOrder,
    cancelOrder,
    getOrderBook,
    healthCheck,
    initFromStorage
  }
}
