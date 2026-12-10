package eoka

// CookiePartitionKey is a partitioned (CHIPS) cookie's partition.
type CookiePartitionKey struct {
	// TopLevelSite is the top-level site the cookie is partitioned under.
	TopLevelSite string `json:"top_level_site"`
	// HasCrossSiteAncestor reports whether the cookie was set in a cross-site frame.
	HasCrossSiteAncestor bool `json:"has_cross_site_ancestor"`
}

// SessionCookie is a cookie in a captured BrowserState.
type SessionCookie struct {
	// Name is the cookie name.
	Name string `json:"name"`
	// Value is the cookie value.
	Value string `json:"value"`
	// Domain is the cookie's domain.
	Domain string `json:"domain"`
	// Path is the cookie's path.
	Path string `json:"path"`
	// Secure restricts the cookie to HTTPS.
	Secure bool `json:"secure"`
	// HTTPOnly hides the cookie from page scripts.
	HTTPOnly bool `json:"http_only"`
	// SameSite is Strict, Lax or None.
	SameSite *string `json:"same_site"`
	// Expires is the expiry in Unix seconds; nil means a session cookie.
	Expires *float64 `json:"expires"`
	// PartitionKey is the CHIPS partition, for a partitioned cookie.
	PartitionKey *CookiePartitionKey `json:"partition_key,omitempty"`
}

// BrowserState is a page's cookies, storage, user agent and URL, from CaptureState.
type BrowserState struct {
	// Cookies are every cookie of the browser session.
	Cookies []SessionCookie `json:"cookies"`
	// LocalStorage is the page origin's localStorage.
	LocalStorage map[string]string `json:"localStorage"`
	// SessionStorage is the page origin's sessionStorage.
	SessionStorage map[string]string `json:"sessionStorage"`
	// UserAgent is the browser's user agent when captured.
	UserAgent string `json:"userAgent"`
	// URL is the page address when captured.
	URL string `json:"url"`
}
