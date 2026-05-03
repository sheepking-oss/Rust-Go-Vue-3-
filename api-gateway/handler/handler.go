package handler

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"net/http"

	"github.com/gin-gonic/gin"
	"go.uber.org/zap"
)

type OrderRequest struct {
	Symbol    string `json:"symbol" binding:"required"`
	Side      string `json:"side" binding:"required"`
	OrderType string `json:"order_type,omitempty"`
	Price     uint64 `json:"price,omitempty"`
	Quantity  uint64 `json:"quantity" binding:"required"`
}

type LoginRequest struct {
	Username string `json:"username" binding:"required"`
	Password string `json:"password" binding:"required"`
}

type APIResponse struct {
	Success bool   `json:"success"`
	Message string `json:"message"`
}

type LoginResponse struct {
	APIResponse
	Token string `json:"token,omitempty"`
}

type MatchingEngineResponse struct {
	Success   bool   `json:"success"`
	OrderID   string `json:"order_id,omitempty"`
	Message   string `json:"message"`
}

type Handler struct {
	matchingAPIURL  string
	jwtMiddleware   JWTMiddleware
}

type JWTMiddleware interface {
	GenerateToken(userID, username string) (string, error)
}

func NewHandler(matchingAPIURL string, jwtMiddleware JWTMiddleware) *Handler {
	return &Handler{
		matchingAPIURL: matchingAPIURL,
		jwtMiddleware:  jwtMiddleware,
	}
}

func (h *Handler) Health(c *gin.Context) {
	c.JSON(http.StatusOK, gin.H{
		"success": true,
		"status":  "ok",
	})
}

func (h *Handler) Login(c *gin.Context) {
	var req LoginRequest
	if err := c.ShouldBindJSON(&req); err != nil {
		c.JSON(http.StatusBadRequest, LoginResponse{
			APIResponse: APIResponse{
				Success: false,
				Message: "Invalid request: " + err.Error(),
			},
		})
		return
	}

	// TODO: Replace with actual user authentication from database
	// This is a simple demo authentication
	if req.Username == "" {
		c.JSON(http.StatusUnauthorized, LoginResponse{
			APIResponse: APIResponse{
				Success: false,
				Message: "Invalid credentials",
			},
		})
		return
	}

	// For demo: userID is derived from username
	userID := fmt.Sprintf("user-%s", req.Username)
	
	token, err := h.jwtMiddleware.GenerateToken(userID, req.Username)
	if err != nil {
		zap.L().Error("Failed to generate token", zap.Error(err))
		c.JSON(http.StatusInternalServerError, LoginResponse{
			APIResponse: APIResponse{
				Success: false,
				Message: "Failed to generate token",
			},
		})
		return
	}

	c.JSON(http.StatusOK, LoginResponse{
		APIResponse: APIResponse{
			Success: true,
			Message: "Login successful",
		},
		Token: token,
	})
}

func (h *Handler) PlaceOrder(c *gin.Context) {
	userID := c.GetString("user_id")
	if userID == "" {
		c.JSON(http.StatusUnauthorized, gin.H{
			"success": false,
			"message": "User not authenticated",
		})
		return
	}

	var req OrderRequest
	if err := c.ShouldBindJSON(&req); err != nil {
		c.JSON(http.StatusBadRequest, gin.H{
			"success": false,
			"message": "Invalid request: " + err.Error(),
		})
		return
	}

	// Forward to matching engine
	orderPayload := map[string]interface{}{
		"user_id":    userID,
		"symbol":     req.Symbol,
		"side":       req.Side,
		"quantity":   req.Quantity,
	}

	if req.OrderType != "" {
		orderPayload["order_type"] = req.OrderType
	}
	if req.Price > 0 {
		orderPayload["price"] = req.Price
	}

	jsonData, err := json.Marshal(orderPayload)
	if err != nil {
		zap.L().Error("Failed to marshal order", zap.Error(err))
		c.JSON(http.StatusInternalServerError, gin.H{
			"success": false,
			"message": "Failed to process order",
		})
		return
	}

	resp, err := http.Post(
		fmt.Sprintf("%s/orders", h.matchingAPIURL),
		"application/json",
		bytes.NewBuffer(jsonData),
	)
	if err != nil {
		zap.L().Error("Failed to contact matching engine", zap.Error(err))
		c.JSON(http.StatusServiceUnavailable, gin.H{
			"success": false,
			"message": "Matching engine unavailable",
		})
		return
	}
	defer resp.Body.Close()

	body, err := io.ReadAll(resp.Body)
	if err != nil {
		c.JSON(http.StatusInternalServerError, gin.H{
			"success": false,
			"message": "Failed to read response",
		})
		return
	}

	var meResp MatchingEngineResponse
	if err := json.Unmarshal(body, &meResp); err != nil {
		zap.L().Warn("Failed to parse matching engine response", zap.String("body", string(body)))
		c.Data(resp.StatusCode, "application/json", body)
		return
	}

	c.JSON(resp.StatusCode, meResp)
}

func (h *Handler) CancelOrder(c *gin.Context) {
	userID := c.GetString("user_id")
	if userID == "" {
		c.JSON(http.StatusUnauthorized, gin.H{
			"success": false,
			"message": "User not authenticated",
		})
		return
	}

	symbol := c.Param("symbol")
	orderID := c.Param("order_id")

	if symbol == "" || orderID == "" {
		c.JSON(http.StatusBadRequest, gin.H{
			"success": false,
			"message": "Symbol and order_id are required",
		})
		return
	}

	// Forward DELETE to matching engine
	req, err := http.NewRequest(
		http.MethodDelete,
		fmt.Sprintf("%s/orders/%s/%s", h.matchingAPIURL, symbol, orderID),
		nil,
	)
	if err != nil {
		zap.L().Error("Failed to create request", zap.Error(err))
		c.JSON(http.StatusInternalServerError, gin.H{
			"success": false,
			"message": "Failed to process request",
		})
		return
	}

	client := &http.Client{}
	resp, err := client.Do(req)
	if err != nil {
		zap.L().Error("Failed to contact matching engine", zap.Error(err))
		c.JSON(http.StatusServiceUnavailable, gin.H{
			"success": false,
			"message": "Matching engine unavailable",
		})
		return
	}
	defer resp.Body.Close()

	body, err := io.ReadAll(resp.Body)
	if err != nil {
		c.JSON(http.StatusInternalServerError, gin.H{
			"success": false,
			"message": "Failed to read response",
		})
		return
	}

	c.Data(resp.StatusCode, "application/json", body)
}

func (h *Handler) GetOrderBook(c *gin.Context) {
	symbol := c.Param("symbol")
	if symbol == "" {
		c.JSON(http.StatusBadRequest, gin.H{
			"success": false,
			"message": "Symbol is required",
		})
		return
	}

	resp, err := http.Get(fmt.Sprintf("%s/orderbook/%s", h.matchingAPIURL, symbol))
	if err != nil {
		zap.L().Error("Failed to contact matching engine", zap.Error(err))
		c.JSON(http.StatusServiceUnavailable, gin.H{
			"success": false,
			"message": "Matching engine unavailable",
		})
		return
	}
	defer resp.Body.Close()

	body, err := io.ReadAll(resp.Body)
	if err != nil {
		c.JSON(http.StatusInternalServerError, gin.H{
			"success": false,
			"message": "Failed to read response",
		})
		return
	}

	c.Data(resp.StatusCode, "application/json", body)
}
