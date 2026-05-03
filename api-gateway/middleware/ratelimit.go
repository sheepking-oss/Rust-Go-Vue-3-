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

type RateLimitPolicy struct {
	RequestsPerSecond float64
	BurstSize         int
}

var (
	DefaultPolicy = RateLimitPolicy{
		RequestsPerSecond: 100.0,
		BurstSize:         200,
	}

	AuthenticatedUserPolicy = RateLimitPolicy{
		RequestsPerSecond: 50.0,
		BurstSize:         100,
	}

	AnonymousIPPolicy = RateLimitPolicy{
		RequestsPerSecond: 20.0,
		BurstSize:         50,
	}
)

type UserRateLimiter struct {
	limiter    *rate.Limiter
	policy     RateLimitPolicy
	lastSeen   time.Time
	identifier string
	userID     string
	isIP       bool
}

func NewUserRateLimiter(identifier string, policy RateLimitPolicy) *UserRateLimiter {
	return &UserRateLimiter{
		limiter:    rate.NewLimiter(rate.Limit(policy.RequestsPerSecond), policy.BurstSize),
		policy:     policy,
		lastSeen:   time.Now(),
		identifier: identifier,
		userID:     extractUserID(identifier),
		isIP:       isIPIdentifier(identifier),
	}
}

func (u *UserRateLimiter) Allow() bool {
	u.lastSeen = time.Now()
	return u.limiter.Allow()
}

func (u *UserRateLimiter) Tokens() float64 {
	return u.limiter.Tokens()
}

func (u *UserRateLimiter) LastSeen() time.Time {
	return u.lastSeen
}

func (u *UserRateLimiter) UserID() string {
	return u.userID
}

func (u *UserRateLimiter) IsIP() bool {
	return u.isIP
}

type RateLimiterRegistry struct {
	limiters    map[string]*UserRateLimiter
	mu          sync.RWMutex
	jwtSecret   []byte
	cleanupTicker *time.Ticker
	stopped     chan struct{}
}

func NewRateLimiterRegistry(jwtSecret string) *RateLimiterRegistry {
	registry := &RateLimiterRegistry{
		limiters:  make(map[string]*UserRateLimiter),
		jwtSecret: []byte(jwtSecret),
		stopped:   make(chan struct{}),
	}

	go registry.startCleanupLoop()

	return registry
}

func (r *RateLimiterRegistry) startCleanupLoop() {
	r.cleanupTicker = time.NewTicker(1 * time.Minute)
	defer r.cleanupTicker.Stop()

	for {
		select {
		case <-r.cleanupTicker.C:
			r.cleanupStaleLimiters()
		case <-r.stopped:
			return
		}
	}
}

func (r *RateLimiterRegistry) cleanupStaleLimiters() {
	r.mu.Lock()
	defer r.mu.Unlock()

	now := time.Now()
	staleThreshold := 5 * time.Minute

	for identifier, limiter := range r.limiters {
		if now.Sub(limiter.LastSeen()) > staleThreshold {
			delete(r.limiters, identifier)
			zap.L().Debug("Cleaned up stale rate limiter",
				zap.String("identifier", identifier),
			)
		}
	}
}

func (r *RateLimiterRegistry) getOrCreateLimiter(identifier string, policy RateLimitPolicy) *UserRateLimiter {
	r.mu.Lock()
	defer r.mu.Unlock()

	limiter, exists := r.limiters[identifier]
	if exists {
		return limiter
	}

	limiter = NewUserRateLimiter(identifier, policy)
	r.limiters[identifier] = limiter

	zap.L().Debug("Created new rate limiter",
		zap.String("identifier", identifier),
		zap.Float64("rps", policy.RequestsPerSecond),
		zap.Int("burst", policy.BurstSize),
	)

	return limiter
}

func (r *RateLimiterRegistry) getLimiterForIdentifier(identifier string) *UserRateLimiter {
	r.mu.RLock()
	defer r.mu.RUnlock()
	return r.limiters[identifier]
}

func (r *RateLimiterRegistry) Allow(identifier string, policy RateLimitPolicy) bool {
	limiter := r.getOrCreateLimiter(identifier, policy)
	return limiter.Allow()
}

func (r *RateLimiterRegistry) AllowWithSmartPolicy(c *gin.Context) (allowed bool, identifier string) {
	userID := r.tryGetUserIDFromToken(c)
	
	if userID != "" {
		identifier = "user:" + userID
		return r.Allow(identifier, AuthenticatedUserPolicy), identifier
	}
	
	if existingID, exists := c.Get("user_id"); exists {
		if idStr, ok := existingID.(string); ok && idStr != "" {
			identifier = "user:" + idStr
			return r.Allow(identifier, AuthenticatedUserPolicy), identifier
		}
	}

	ip := r.getClientIP(c)
	identifier = "ip:" + ip
	return r.Allow(identifier, AnonymousIPPolicy), identifier
}

func (r *RateLimiterRegistry) tryGetUserIDFromToken(c *gin.Context) string {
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
		return r.jwtSecret, nil
	})

	if err != nil || !token.Valid {
		return ""
	}

	return claims.UserID
}

func (r *RateLimiterRegistry) getClientIP(c *gin.Context) string {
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

func (r *RateLimiterRegistry) Stop() {
	select {
	case <-r.stopped:
	default:
		close(r.stopped)
	}
	
	if r.cleanupTicker != nil {
		r.cleanupTicker.Stop()
	}
}

func (r *RateLimiterRegistry) GetStats() map[string]interface{} {
	r.mu.RLock()
	defer r.mu.RUnlock()

	stats := make(map[string]interface{})
	userCount := 0
	ipCount := 0
	
	for _, limiter := range r.limiters {
		if limiter.IsIP() {
			ipCount++
		} else {
			userCount++
		}
	}
	
	stats["total_limiters"] = len(r.limiters)
	stats["user_limiters"] = userCount
	stats["ip_limiters"] = ipCount
	
	return stats
}

func (r *RateLimiterRegistry) Limit() gin.HandlerFunc {
	return func(c *gin.Context) {
		ip := r.getClientIP(c)
		identifier := "ip:" + ip
		
		if !r.Allow(identifier, DefaultPolicy) {
			zap.L().Warn("Rate limit exceeded (IP)",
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

func (r *RateLimiterRegistry) LimitByUser() gin.HandlerFunc {
	return func(c *gin.Context) {
		identifier := "ip:" + r.getClientIP(c)
		
		if userID, exists := c.Get("user_id"); exists {
			if idStr, ok := userID.(string); ok {
				identifier = "user:" + idStr
			}
		}
		
		if !r.Allow(identifier, AuthenticatedUserPolicy) {
			zap.L().Warn("Rate limit exceeded (User)",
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

func (r *RateLimiterRegistry) LimitSmart() gin.HandlerFunc {
	return func(c *gin.Context) {
		allowed, identifier := r.AllowWithSmartPolicy(c)
		
		if !allowed {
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

func NewRateLimiter(rps float64, burst int, enabled bool, jwtSecret string) *RateLimiter {
	registry := NewRateLimiterRegistry(jwtSecret)
	
	return &RateLimiter{
		registry:    registry,
		rps:         rps,
		burst:       burst,
		enabled:     enabled,
		jwtSecret:   []byte(jwtSecret),
	}
}

type RateLimiter struct {
	registry    *RateLimiterRegistry
	rps         float64
	burst       int
	enabled     bool
	jwtSecret   []byte
}

func (rl *RateLimiter) Limit() gin.HandlerFunc {
	return func(c *gin.Context) {
		if !rl.enabled {
			c.Next()
			return
		}
		rl.registry.Limit()(c)
	}
}

func (rl *RateLimiter) LimitByUser() gin.HandlerFunc {
	return func(c *gin.Context) {
		if !rl.enabled {
			c.Next()
			return
		}
		rl.registry.LimitByUser()(c)
	}
}

func (rl *RateLimiter) LimitSmart() gin.HandlerFunc {
	return func(c *gin.Context) {
		if !rl.enabled {
			c.Next()
			return
		}
		rl.registry.LimitSmart()(c)
	}
}

func (rl *RateLimiter) Stop() {
	if rl.registry != nil {
		rl.registry.Stop()
	}
}

func extractUserID(identifier string) string {
	if strings.HasPrefix(identifier, "user:") {
		return strings.TrimPrefix(identifier, "user:")
	}
	return ""
}

func isIPIdentifier(identifier string) bool {
	return strings.HasPrefix(identifier, "ip:")
}

type Claims struct {
	UserID   string `json:"user_id"`
	Username string `json:"username"`
	jwt.RegisteredClaims
}
