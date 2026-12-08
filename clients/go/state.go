package eoka

// CookiePartitionKey is a partitioned (CHIPS) cookie's partition.
type CookiePartitionKey struct {
	TopLevelSite         string `json:"top_level_site"`
	HasCrossSiteAncestor bool   `json:"has_cross_site_ancestor"`
}

// SessionCookie is a cookie in a captured BrowserState.
type SessionCookie struct {
	Name         string              `json:"name"`
	Value        string              `json:"value"`
	Domain       string              `json:"domain"`
	Path         string              `json:"path"`
	Secure       bool                `json:"secure"`
	HTTPOnly     bool                `json:"http_only"`
	SameSite     *string             `json:"same_site"`
	Expires      *float64            `json:"expires"`
	PartitionKey *CookiePartitionKey `json:"partition_key,omitempty"`
}

// BrowserState is a page's cookies, storage, user agent and URL, from CaptureState.
type BrowserState struct {
	Cookies        []SessionCookie   `json:"cookies"`
	LocalStorage   map[string]string `json:"localStorage"`
	SessionStorage map[string]string `json:"sessionStorage"`
	UserAgent      string            `json:"userAgent"`
	URL            string            `json:"url"`
}
