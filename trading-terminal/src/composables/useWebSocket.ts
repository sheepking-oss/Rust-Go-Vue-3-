import { ref, onUnmounted } from 'vue'

type WebSocketStatus = 'disconnected' | 'connecting' | 'connected'
type MessageHandler = (data: any) => void

export function useWebSocket() {
  const ws = ref<WebSocket | null>(null)
  const isConnected = ref(false)
  const status = ref<WebSocketStatus>('disconnected')
  const reconnectAttempts = ref(0)
  const maxReconnectAttempts = 10
  const reconnectDelay = 1000

  const messageHandlers = ref<MessageHandler[]>([])
  const reconnectTimer = ref<NodeJS.Timeout | null>(null)

  function connect(url: string): void {
    if (status.value === 'connecting') return
    if (ws.value?.readyState === WebSocket.OPEN) return

    status.value = 'connecting'

    try {
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      const wsUrl = url.startsWith('ws') ? url : `${protocol}//${window.location.host}${url}`
      
      ws.value = new WebSocket(wsUrl)

      ws.value.onopen = () => {
        status.value = 'connected'
        isConnected.value = true
        reconnectAttempts.value = 0
        console.log('WebSocket connected')
      }

      ws.value.onclose = (event) => {
        status.value = 'disconnected'
        isConnected.value = false
        console.log('WebSocket closed', event.code, event.reason)
        
        if (reconnectAttempts.value < maxReconnectAttempts) {
          const delay = reconnectDelay * Math.pow(1.5, reconnectAttempts.value)
          reconnectAttempts.value++
          
          console.log(`Reconnecting in ${delay}ms (attempt ${reconnectAttempts.value})...`)
          
          if (reconnectTimer.value) {
            clearTimeout(reconnectTimer.value)
          }
          
          reconnectTimer.value = setTimeout(() => {
            connect(url)
          }, delay)
        }
      }

      ws.value.onerror = (error) => {
        console.error('WebSocket error:', error)
        status.value = 'disconnected'
        isConnected.value = false
      }

      ws.value.onmessage = (event) => {
        try {
          const data = event.data
          let parsedData: any
          
          if (typeof data === 'string') {
            parsedData = JSON.parse(data)
          } else {
            parsedData = data
          }
          
          messageHandlers.value.forEach(handler => {
            handler(parsedData)
          })
        } catch (e) {
          console.error('Failed to handle WebSocket message:', e)
        }
      }
    } catch (error) {
      console.error('Failed to create WebSocket:', error)
      status.value = 'disconnected'
    }
  }

  function disconnect(): void {
    if (reconnectTimer.value) {
      clearTimeout(reconnectTimer.value)
      reconnectTimer.value = null
    }
    
    reconnectAttempts.value = 0
    
    if (ws.value) {
      ws.value.close(1000, 'User initiated disconnect')
      ws.value = null
    }
    
    status.value = 'disconnected'
    isConnected.value = false
  }

  function sendMessage(message: any): void {
    if (ws.value?.readyState === WebSocket.OPEN) {
      const jsonString = typeof message === 'string' ? message : JSON.stringify(message)
      ws.value.send(jsonString)
    } else {
      console.warn('WebSocket not connected, cannot send message')
    }
  }

  function onMessage(handler: MessageHandler): () => void {
    messageHandlers.value.push(handler)
    
    return () => {
      const index = messageHandlers.value.indexOf(handler)
      if (index !== -1) {
        messageHandlers.value.splice(index, 1)
      }
    }
  }

  onUnmounted(() => {
    disconnect()
  })

  return {
    ws,
    isConnected,
    status,
    reconnectAttempts,
    connect,
    disconnect,
    sendMessage,
    onMessage
  }
}
