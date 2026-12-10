package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
)

// ProtocolVersion is the sidecar protocol version.
type ProtocolVersion struct {
	// Major changes on breaking protocol changes.
	Major uint32 `json:"major"`
	// Minor changes on compatible additions.
	Minor uint32 `json:"minor"`
}

var clientProtocol = ProtocolVersion{Major: 4, Minor: 0}

// TransportLimits are the server's message size and concurrency limits.
type TransportLimits struct {
	// MaxMessageBytes is the largest message the server accepts.
	MaxMessageBytes int `json:"maxMessageBytes"`
	// MaxInFlight is how many requests may be outstanding at once.
	MaxInFlight int `json:"maxInFlight"`
}

// ServerInfo is what eoka-server reported when the session started.
type ServerInfo struct {
	// Protocol is the server's sidecar protocol version.
	Protocol ProtocolVersion `json:"protocol"`
	// ServerVersion is the eoka-server release.
	ServerVersion string `json:"serverVersion"`
	// CoreVersion is the eoka library version inside it.
	CoreVersion string `json:"coreVersion"`
	// Methods are the protocol methods the server offers.
	Methods []string `json:"methods"`
	// Capabilities are the optional features the server negotiated.
	Capabilities []string `json:"capabilities"`
	// Limits bound messages and requests in flight.
	Limits TransportLimits `json:"limits"`
}

// ServerInfo returns a copy of the server's hello reply.
func (b *Browser) ServerInfo() ServerInfo {
	info := b.info
	info.Methods = append([]string(nil), info.Methods...)
	info.Capabilities = append([]string(nil), info.Capabilities...)
	return info
}

func (b *Browser) hello(ctx context.Context, requiredMethods ...string) error {
	var raw json.RawMessage
	if err := b.t.call(ctx, "server.hello", map[string]any{"protocol": clientProtocol}, &raw); err != nil {
		if errors.Is(err, ClassUnknownMethod) || errors.Is(err, ClassProtocolMismatch) {
			var serverError *Error
			errors.As(err, &serverError)
			message := fmt.Sprintf("server does not support sidecar protocol %d.%d (%v); provide a compatible eoka-server with WithServerPath or EOKA_SERVER_BIN; the pinned %s download is not upgraded automatically", clientProtocol.Major, clientProtocol.Minor, err, serverReleaseVersion)
			failure := codedError(CodeProtocolMismatch, message)
			failure.Data = serverError.Data
			return failure
		}
		return sdkError(ClassProtocolMismatch, CodeProtocolMismatch, err, "server.hello failed before browser session creation")
	}
	var shape struct {
		Protocol *struct {
			Major *uint32 `json:"major"`
			Minor *uint32 `json:"minor"`
		} `json:"protocol"`
	}
	var info ServerInfo
	if err := json.Unmarshal(raw, &info); err != nil {
		return codedError(CodeProtocolMismatch, "invalid server.hello result: "+err.Error())
	}
	if err := json.Unmarshal(raw, &shape); err != nil || shape.Protocol == nil || shape.Protocol.Major == nil || shape.Protocol.Minor == nil {
		return codedError(CodeProtocolMismatch, "server.hello omitted its protocol version")
	}
	if info.Protocol.Major != clientProtocol.Major {
		return codedError(CodeProtocolMismatch, fmt.Sprintf("server protocol %d.%d is incompatible with client protocol %d.%d", info.Protocol.Major, info.Protocol.Minor, clientProtocol.Major, clientProtocol.Minor))
	}
	if info.ServerVersion == "" || info.CoreVersion == "" || info.Limits.MaxMessageBytes <= 0 || info.Limits.MaxInFlight <= 0 || info.Methods == nil || info.Capabilities == nil {
		return codedError(CodeProtocolMismatch, "server.hello omitted versions, methods, capabilities or positive transport limits")
	}
	methods := make(map[string]bool, len(info.Methods))
	for _, method := range info.Methods {
		methods[method] = true
	}
	capabilities := make(map[string]bool, len(info.Capabilities))
	for _, capability := range info.Capabilities {
		capabilities[capability] = true
	}
	if len(requiredMethods) == 0 {
		requiredMethods = []string{"browser.launch"}
	}
	for _, method := range append([]string{"server.hello", "server.shutdown"}, requiredMethods...) {
		if !methods[method] {
			return codedError(CodeProtocolMismatch, "server does not advertise required method "+method)
		}
	}
	if !capabilities["gracefulShutdown"] {
		return codedError(CodeProtocolMismatch, "server does not advertise required capability gracefulShutdown")
	}
	b.t.mu.Lock()
	b.t.methods = methods
	b.t.capabilities = capabilities
	b.t.messageLimit = min(maxMessageBytes, info.Limits.MaxMessageBytes)
	b.t.inFlightLimit = min(maxInFlight, info.Limits.MaxInFlight)
	b.t.mu.Unlock()
	b.info = info
	return nil
}
