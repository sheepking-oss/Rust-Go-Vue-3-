package middleware

import (
	"net/http"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"go.uber.org/zap"
	"golang.org/x/time/rate"
)

type RateLimiter struct {
	visitors   map[string]*visitor
	mu         sync.RWMutex
	rps        float64
	burst      int
	enabled    bool
	cleanupTicker *time.Ticker
}

type visitor struct {
	limiter  *rate.Limiter
	lastSeen time.Time
}

func NewRateLimiter(rps float64, burst int, enabled bool) *RateLimiter {
	rl := &RateLimiter{
		visitors:   make(map[string]*visitor),
		rps:        rps,
		burst:      burst,
		enabled:    enabled,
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

func (rl *RateLimiter) getClientIdentifier(c *gin.Context) string {
	ip := c.ClientIP()
	forwarded := c.GetHeader("X-Forwarded-For")
	if forwarded != "" {
		ip = forwarded
	}
	return "ip:" + ip
}

func (rl *RateLimiter) getUserIdentifier(c *gin.Context) string {
	userID, exists := c.Get("user_id")
	if exists {
		return "user:" + userID.(string)
	}
	return rl.getClientIdentifier(c)
}

func (rl *RateLimiter) Stop() {
	if rl.cleanupTicker != nil {
		rl.cleanupTicker.Stop()
	}
}
