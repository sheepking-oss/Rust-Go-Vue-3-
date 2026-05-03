package websocket

import (
	"encoding/json"
	"fmt"
	"net/http"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/gorilla/websocket"
	"go.uber.org/zap"
)

var upgrader = websocket.Upgrader{
	ReadBufferSize:  1024,
	WriteBufferSize: 1024,
	CheckOrigin: func(r *http.Request) bool {
		return true
	},
}

type WebSocketMessage struct {
	Type    string          `json:"type"`
	Symbols []string        `json:"symbols,omitempty"`
	Data    json.RawMessage `json:"data,omitempty"`
}

type Client struct {
	ID         string
	Conn       *websocket.Conn
	Send       chan []byte
	Symbols    map[string]bool
	SymbolsMu  sync.RWMutex
}

type WebSocketProxy struct {
	matchingWSURL  string
	clients        map[string]*Client
	clientsMu      sync.RWMutex
	upstreamConn   *websocket.Conn
	upstreamMu     sync.Mutex
	subscriptions  map[string]int
	subscriptionsMu sync.RWMutex
}

func NewWebSocketProxy(matchingWSURL string) *WebSocketProxy {
	return &WebSocketProxy{
		matchingWSURL: matchingWSURL,
		clients:       make(map[string]*Client),
		subscriptions: make(map[string]int),
	}
}

func (p *WebSocketProxy) HandleWebSocket(c *gin.Context) {
	conn, err := upgrader.Upgrade(c.Writer, c.Request, nil)
	if err != nil {
		zap.L().Error("Failed to upgrade connection", zap.Error(err))
		return
	}

	clientID := fmt.Sprintf("client-%d", time.Now().UnixNano())
	client := &Client{
		ID:      clientID,
		Conn:    conn,
		Send:    make(chan []byte, 256),
		Symbols: make(map[string]bool),
	}

	p.clientsMu.Lock()
	p.clients[clientID] = client
	p.clientsMu.Unlock()

	zap.L().Info("New WebSocket client connected", zap.String("id", clientID))

	go p.readPump(client)
	go p.writePump(client)
}

func (p *WebSocketProxy) readPump(client *Client) {
	defer func() {
		p.cleanupClient(client)
	}()

	client.Conn.SetReadLimit(512)
	client.Conn.SetReadDeadline(time.Now().Add(60 * time.Second))
	client.Conn.SetPongHandler(func(string) error {
		client.Conn.SetReadDeadline(time.Now().Add(60 * time.Second))
		return nil
	})

	for {
		_, message, err := client.Conn.ReadMessage()
		if err != nil {
			if websocket.IsUnexpectedCloseError(err, websocket.CloseGoingAway, websocket.CloseAbnormalClosure) {
				zap.L().Error("WebSocket read error", zap.Error(err))
			}
			break
		}

		var msg WebSocketMessage
		if err := json.Unmarshal(message, &msg); err != nil {
			zap.L().Warn("Invalid WebSocket message", zap.Error(err))
			continue
		}

		p.handleClientMessage(client, &msg)
	}
}

func (p *WebSocketProxy) writePump(client *Client) {
	ticker := time.NewTicker(30 * time.Second)
	defer func() {
		ticker.Stop()
		client.Conn.Close()
	}()

	for {
		select {
		case message, ok := <-client.Send:
			client.Conn.SetWriteDeadline(time.Now().Add(10 * time.Second))
			if !ok {
				client.Conn.WriteMessage(websocket.CloseMessage, []byte{})
				return
			}

			w, err := client.Conn.NextWriter(websocket.TextMessage)
			if err != nil {
				return
			}
			w.Write(message)

			n := len(client.Send)
			for i := 0; i < n; i++ {
				w.Write([]byte{'\n'})
				w.Write(<-client.Send)
			}

			if err := w.Close(); err != nil {
				return
			}

		case <-ticker.C:
			client.Conn.SetWriteDeadline(time.Now().Add(10 * time.Second))
			if err := client.Conn.WriteMessage(websocket.PingMessage, nil); err != nil {
				return
			}
		}
	}
}

func (p *WebSocketProxy) handleClientMessage(client *Client, msg *WebSocketMessage) {
	switch msg.Type {
	case "subscribe":
		p.handleSubscribe(client, msg.Symbols)
	case "unsubscribe":
		p.handleUnsubscribe(client, msg.Symbols)
	}
}

func (p *WebSocketProxy) handleSubscribe(client *Client, symbols []string) {
	client.SymbolsMu.Lock()
	defer client.SymbolsMu.Unlock()

	for _, symbol := range symbols {
		client.Symbols[symbol] = true

		p.subscriptionsMu.Lock()
		p.subscriptions[symbol]++
		needsUpstream := p.subscriptions[symbol] == 1
		p.subscriptionsMu.Unlock()

		if needsUpstream {
			go p.subscribeUpstream(symbol)
		}
	}

	zap.L().Info("Client subscribed",
		zap.String("client", client.ID),
		zap.Strings("symbols", symbols),
	)
}

func (p *WebSocketProxy) handleUnsubscribe(client *Client, symbols []string) {
	client.SymbolsMu.Lock()
	defer client.SymbolsMu.Unlock()

	for _, symbol := range symbols {
		delete(client.Symbols, symbol)

		p.subscriptionsMu.Lock()
		p.subscriptions[symbol]--
		if p.subscriptions[symbol] <= 0 {
			delete(p.subscriptions, symbol)
			go p.unsubscribeUpstream(symbol)
		}
		p.subscriptionsMu.Unlock()
	}

	zap.L().Info("Client unsubscribed",
		zap.String("client", client.ID),
		zap.Strings("symbols", symbols),
	)
}

func (p *WebSocketProxy) subscribeUpstream(symbol string) {
	p.ensureUpstreamConnection()

	msg := map[string]interface{}{
		"type":    "Subscribe",
		"symbols": []string{symbol},
	}

	data, _ := json.Marshal(msg)

	p.upstreamMu.Lock()
	defer p.upstreamMu.Unlock()

	if p.upstreamConn != nil {
		p.upstreamConn.WriteMessage(websocket.TextMessage, data)
	}
}

func (p *WebSocketProxy) unsubscribeUpstream(symbol string) {
	p.ensureUpstreamConnection()

	msg := map[string]interface{}{
		"type":    "Unsubscribe",
		"symbols": []string{symbol},
	}

	data, _ := json.Marshal(msg)

	p.upstreamMu.Lock()
	defer p.upstreamMu.Unlock()

	if p.upstreamConn != nil {
		p.upstreamConn.WriteMessage(websocket.TextMessage, data)
	}
}

func (p *WebSocketProxy) ensureUpstreamConnection() {
	p.upstreamMu.Lock()
	defer p.upstreamMu.Unlock()

	if p.upstreamConn != nil {
		return
	}

	conn, _, err := websocket.DefaultDialer.Dial(p.matchingWSURL, nil)
	if err != nil {
		zap.L().Error("Failed to connect to matching engine WebSocket", zap.Error(err))
		return
	}

	p.upstreamConn = conn

	go p.listenUpstream()
}

func (p *WebSocketProxy) listenUpstream() {
	for {
		if p.upstreamConn == nil {
			time.Sleep(1 * time.Second)
			continue
		}

		_, message, err := p.upstreamConn.ReadMessage()
		if err != nil {
			zap.L().Error("Upstream WebSocket error", zap.Error(err))
			p.upstreamMu.Lock()
			p.upstreamConn = nil
			p.upstreamMu.Unlock()
			time.Sleep(1 * time.Second)
			continue
		}

		p.broadcastToClients(message)
	}
}

func (p *WebSocketProxy) broadcastToClients(message []byte) {
	p.clientsMu.RLock()
	defer p.clientsMu.RUnlock()

	for _, client := range p.clients {
		client.SymbolsMu.RLock()
		select {
		case client.Send <- message:
		default:
			close(client.Send)
			delete(p.clients, client.ID)
		}
		client.SymbolsMu.RUnlock()
	}
}

func (p *WebSocketProxy) cleanupClient(client *Client) {
	client.Conn.Close()

	p.clientsMu.Lock()
	delete(p.clients, client.ID)
	p.clientsMu.Unlock()

	client.SymbolsMu.Lock()
	defer client.SymbolsMu.Unlock()

	for symbol := range client.Symbols {
		p.subscriptionsMu.Lock()
		p.subscriptions[symbol]--
		if p.subscriptions[symbol] <= 0 {
			delete(p.subscriptions, symbol)
		}
		p.subscriptionsMu.Unlock()
	}

	zap.L().Info("Client disconnected", zap.String("id", client.ID))
}
