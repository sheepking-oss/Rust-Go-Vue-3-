package middleware

import (
	"fmt"
	"net/http"
	"strings"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/golang-jwt/jwt/v5"
	"go.uber.org/zap"
	"golang.org/x/time/rate"
)

type RateLimiter struct {
	visitors   map[string]*visitor
	mu         sync.RWMutex
	rps        float64
	burst      int
	enabled    bool
	jwtSecret  []byte
	cleanupTicker *time.Ticker
}

type visitor struct {
	limiter  *rate.Limiter
	lastSeen time.Time
}

func NewRateLimiter(rps float64, burst int, enabled bool, jwtSecret string) *RateLimiter {
	rl := &RateLimiter{
		visitors:   make(map[string]*visitor),
		rps:        rps,
		burst:      burst,
		enabled:    enabled,
		jwtSecret:  []byte(jwtSecret),
	}

	go rl.cleanupVisitors()

	return rl
}

func (rl *RateLimiter) getLimiter(identifier string) *rate.Limiter {
	rl.mu.Lock()
	defer rl.mu.Unlock()

	v, exists := rl.visitors[identifier]
	if !exists {
		limiter := rate.NewLimiter(rate.Limit(rl.rps), rl.burst)
		rl.visitors[identifier] = &visitor{limiter, time.Now()}
		return limiter
	}

	v.lastSeen = time.Now()
	return v.limiter
}

func (rl *RateLimiter) cleanupVisitors() {
	rl.cleanupTicker = time.NewTicker(time.Minute)
	defer rl.cleanupTicker.Stop()

	for range rl.cleanupTicker.C {
		rl.mu.Lock()
		for identifier, v := range rl.visitors {
			if time.Since(v.lastSeen) > 3*time.Minute {
				delete(rl.visitors, identifier)
			}
		}
		rl.mu.Unlock()
	}
}

func (rl *RateLimiter) Limit() gin.HandlerFunc {
	return func(c *gin.Context) {
		if !rl.enabled {
			c.Next()
			return
		}

		identifier := rl.getClientIdentifier(c)
		limiter := rl.getLimiter(identifier)

		if !limiter.Allow() {
			zap.L().Warn("Rate limit exceeded",
				zap.String("client", identifier),
				zap.String("path", c.Request.URL.Path),
			)

			c.AbortWithStatusJSON(http.StatusTooManyRequests, gin.H{
				"success": false,
				"message": "Rate limit exceeded. Please try again later.",
				"retry_after": int(1.0 / rl.rps * 2),
			})
			return
		}

		c.Next()
	}
}

func (rl *RateLimiter) LimitByUser() gin.HandlerFunc {
	return func(c *gin.Context) {
		if !rl.enabled {
			c.Next()
			return
		}

		identifier := rl.getUserIdentifier(c)
		limiter := rl.getLimiter(identifier)

		if !limiter.Allow() {
			zap.L().Warn("User rate limit exceeded",
				zap.String("user", identifier),
				zap.String("path", c.Request.URL.Path),
			)

			c.AbortWithStatusJSON(http.StatusTooManyRequests, gin.H{
				"success": false,
				"message": "Rate limit exceeded. Please try again later.",
			})
			return
		}

		c.Next()
	}
}

func (rl *RateLimiter) LimitSmart() gin.HandlerFunc {
	return func(c *gin.Context) {
		if !rl.enabled {
			c.Next()
			return
		}

		identifier := rl.getSmartIdentifier(c)
		limiter := rl.getLimiter(identifier)

		if !limiter.Allow() {
			zap.L().Warn("Smart rate limit exceeded",
				zap.String("identifier", identifier),
				zap.String("path", c.Request.URL.Path),
			)

			c.AbortWithStatusJSON(http.StatusTooManyRequests, gin.H{
				"success": false,
				"message": "Rate limit exceeded. Please try again later.",
			})
			return
		}

		c.Set("rate_limit_identifier", identifier)
		c.Next()
	}
}

func (rl *RateLimiter) getSmartIdentifier(c *gin.Context) string {
	userID := rl.tryGetUserIDFromToken(c)
	if userID != "" {
		return "user:" + userID
	}
	
	if existingID, exists := c.Get("user_id"); exists {
		if idStr, ok := existingID.(string); ok && idStr != "" {
			return "user:" + idStr
		}
	}

	return "ip:" + rl.getClientIP(c)
}

func (rl *RateLimiter) tryGetUserIDFromToken(c *gin.Context) string {
	authHeader := c.GetHeader("Authorization")
	if authHeader == "" {
		return ""
	}

	parts := strings.SplitN(authHeader, " ", 2)
	if !(len(parts) == 2 && strings.EqualFold(parts[0], "Bearer")) {
		return ""
	}

	tokenString := parts[1]
	
	claims := &Claims{}
	token, err := jwt.ParseWithClaims(tokenString, claims, func(token *jwt.Token) (interface{}, error) {
		if _, ok := token.Method.(*jwt.SigningMethodHMAC); !ok {
			return nil, fmt.Errorf("unexpected signing method: %v", token.Header["alg"])
		}
		return rl.jwtSecret, nil
	})

	if err != nil || !token.Valid {
		return ""
	}

	return claims.UserID
}

func (rl *RateLimiter) getClientIdentifier(c *gin.Context) string {
	return "ip:" + rl.getClientIP(c)
}

func (rl *RateLimiter) getUserIdentifier(c *gin.Context) string {
	userID, exists := c.Get("user_id")
	if exists {
		if idStr, ok := userID.(string); ok {
			return "user:" + idStr
		}
	}
	return rl.getClientIdentifier(c)
}

func (rl *RateLimiter) getClientIP(c *gin.Context) string {
	ip := c.ClientIP()
	
	forwarded := c.GetHeader("X-Forwarded-For")
	if forwarded != "" {
		parts := strings.Split(forwarded, ",")
		if len(parts) > 0 {
			ip = strings.TrimSpace(parts[0])
		}
	}
	
	realIP := c.GetHeader("X-Real-IP")
	if realIP != "" {
		ip = realIP
	}
	
	return ip
}

func (rl *RateLimiter) Stop() {
	if rl.cleanupTicker != nil {
		rl.cleanupTicker.Stop()
	}
}

type LimitConfig struct {
	RequestsPerSecond float64
	BurstSize         int
}

var DefaultLimitConfig = LimitConfig{
	RequestsPerSecond: 100.0,
	BurstSize:         200,
}

var PerUserLimitConfig = LimitConfig{
	RequestsPerSecond: 50.0,
	BurstSize:         100,
}

var PerIPLimitConfig = LimitConfig{
	RequestsPerSecond: 20.0,
	BurstSize:         50,
}
