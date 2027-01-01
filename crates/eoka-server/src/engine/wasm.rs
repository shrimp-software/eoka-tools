use eoka_protocol::{WasmFindArgs, WasmReadArgs, WasmWriteArgs};
use serde_json::Value;

use super::ServerError;
use eoka_protocol::DetailCode;
use eoka_protocol::{Answer, Reply};

fn parse_addr(s: &str) -> Result<usize, ServerError> {
    let s = s.trim();
    let invalid = |message: String| ServerError::coded(DetailCode::InvalidInput, message);
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16)
            .map_err(|e| invalid(format!("Invalid hex address '{s}': {e}")))
    } else {
        s.parse()
            .map_err(|e| invalid(format!("Invalid address '{s}': {e}")))
    }
}

fn wasm_memory_expr(memory: Option<&str>) -> String {
    match memory {
        Some(expr) => expr.to_string(),
        None => {
            r"(window.__ft?.mem || window.Module?.wasmMemory || window.Module?.HEAPU8?.buffer && {buffer: window.Module.HEAPU8.buffer} || (() => { for (const k of Object.keys(window)) { try { if (window[k] instanceof WebAssembly.Memory) return window[k]; } catch(e){} } return null; })())".to_string()
        }
    }
}

fn hex_to_byte_array(hex: &str) -> String {
    hex.as_bytes()
        .chunks(2)
        .map(|pair| format!("0x{}{}", pair[0] as char, pair[1] as char))
        .collect::<Vec<_>>()
        .join(",")
}

impl super::scope::PageScope {
    pub(super) async fn cmd_wasm_info(&self) -> Answer {
        let tab = self.require_tab()?;
        let js = include_str!("js/wasm_info.js");
        let result: String = tab.page.eval(js).no_await().await?;
        let parsed: Value = serde_json::from_str(&result).unwrap_or(Value::Array(vec![]));
        Ok(Reply::Data(parsed))
    }

    pub(super) async fn cmd_wasm_read(&self, args: &WasmReadArgs) -> Answer {
        let addr = parse_addr(args.addr.as_str())?;
        let len = args.len;
        let memory = args.memory.as_deref();

        let tab = self.require_tab()?;
        let mem_expr = wasm_memory_expr(memory);

        let chunk_size = 65536;
        let mut hex_output = String::new();
        let mut offset = 0;

        while offset < len {
            let chunk_len = (len - offset).min(chunk_size);
            let js = format!(
                r"(() => {{
                    const mem = {mem_expr};
                    if (!mem || !mem.buffer) return null;
                    const buf = new Uint8Array(mem.buffer, {addr} + {offset}, {chunk_len});
                    return Array.from(buf).map(b => b.toString(16).padStart(2, '0')).join('');
                }})()",
            );
            let chunk: Option<String> = tab.page.eval(&js).no_await().await?;
            let Some(chunk) = chunk.filter(|chunk| !chunk.is_empty()) else {
                return Err(ServerError::coded(
                    DetailCode::WasmMemoryUnavailable,
                    format!("WASM memory not found or address out of bounds (tried {mem_expr})"),
                ));
            };
            hex_output.push_str(&chunk);
            offset += chunk_len;
        }

        let mut formatted = String::new();
        let bytes_per_line = 16;
        for (i, chunk) in hex_output.as_bytes().chunks(bytes_per_line * 2).enumerate() {
            let line_addr = addr.checked_add(i * bytes_per_line).ok_or_else(|| {
                ServerError::coded(
                    DetailCode::InvalidInput,
                    "Address overflow while formatting WASM memory dump",
                )
            })?;
            use std::fmt::Write;
            let _ = write!(formatted, "{line_addr:08x}  ");
            for (j, pair) in chunk.chunks(2).enumerate() {
                if j == 8 {
                    formatted.push(' ');
                }
                formatted.push(pair[0] as char);
                formatted.push(pair[1] as char);
                formatted.push(' ');
            }
            formatted.push('\n');
        }

        Ok(Reply::text(formatted))
    }

    pub(super) async fn cmd_wasm_write(&self, args: &WasmWriteArgs) -> Answer {
        let addr = parse_addr(args.addr.as_str())?;
        let hex = args.hex.as_str();
        let memory = args.memory.as_deref();

        let hex_clean: String = hex.chars().filter(char::is_ascii_hexdigit).collect();
        if !hex_clean.len().is_multiple_of(2) {
            return Err(ServerError::coded(
                DetailCode::InvalidInput,
                "Hex string must have even length",
            ));
        }

        let mem_expr = wasm_memory_expr(memory);
        let js = format!(
            r"(() => {{
                const mem = {mem};
                if (!mem || !mem.buffer) return 'error: WASM memory not found';
                const bytes = new Uint8Array([{byte_array}]);
                new Uint8Array(mem.buffer).set(bytes, {addr});
                return 'ok';
            }})()",
            mem = mem_expr,
            addr = addr,
            byte_array = hex_to_byte_array(&hex_clean),
        );

        let tab = self.require_tab()?;
        let result: String = tab.page.eval(&js).no_await().await?;
        if result.starts_with("error:") {
            return Err(ServerError::coded(
                DetailCode::WasmMemoryUnavailable,
                result,
            ));
        }

        Ok(Reply::text(format!(
            "Wrote {} bytes at 0x{:x}",
            hex_clean.len() / 2,
            addr
        )))
    }

    pub(super) async fn cmd_wasm_find(&self, args: &WasmFindArgs) -> Answer {
        let pattern = args.pattern.as_str();
        let memory = args.memory.as_deref();
        let max = args.max;
        let start = args
            .start
            .as_deref()
            .map(parse_addr)
            .transpose()?
            .unwrap_or(0);
        let end = args.end.as_deref().map(parse_addr).transpose()?;

        let pattern_clean: String = pattern.chars().filter(char::is_ascii_hexdigit).collect();
        if !pattern_clean.len().is_multiple_of(2) || pattern_clean.is_empty() {
            return Err(ServerError::coded(
                DetailCode::InvalidInput,
                "Pattern must be non-empty hex with even length",
            ));
        }

        let mem_expr = wasm_memory_expr(memory);
        let end_expr = match end {
            Some(e) => format!("{e}"),
            None => "buf.length".to_string(),
        };

        let js = format!(
            r"(() => {{
                const mem = {mem};
                if (!mem || !mem.buffer) return JSON.stringify({{error: 'WASM memory not found'}});
                const buf = new Uint8Array(mem.buffer);
                const pattern = [{byte_array}];
                const results = [];
                const end = Math.min({end_expr}, buf.length);
                const resume = [0];
                for (let i = 1, k = 0; i < pattern.length; i++) {{
                    while (k > 0 && pattern[i] !== pattern[k]) k = resume[k - 1];
                    if (pattern[i] === pattern[k]) k++;
                    resume.push(k);
                }}
                for (let i = {start}, matched = 0; i < end; i++) {{
                    const byte = buf[i];
                    while (matched > 0 && byte !== pattern[matched]) matched = resume[matched - 1];
                    if (byte === pattern[matched]) matched++;
                    if (matched === pattern.length) {{
                        results.push(i - pattern.length + 1);
                        if (results.length >= {max}) break;
                        matched = resume[matched - 1];
                    }}
                }}
                return JSON.stringify({{matches: results, searched: end - {start}}});
            }})()",
            mem = mem_expr,
            byte_array = hex_to_byte_array(&pattern_clean),
            start = start,
            end_expr = end_expr,
            max = max,
        );

        let tab = self.require_tab()?;
        let result: String = tab.page.eval(&js).no_await().await?;
        let parsed: Value = serde_json::from_str(&result).unwrap_or(Value::Null);

        if let Some(err) = parsed.get("error").and_then(|v| v.as_str()) {
            return Err(ServerError::coded(DetailCode::WasmMemoryUnavailable, err));
        }

        let matches = parsed.get("matches").and_then(|v| v.as_array());
        let searched = parsed
            .get("searched")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);

        match matches {
            Some(addrs) if !addrs.is_empty() => {
                let mut out = format!(
                    "Found {} matches (searched {} bytes):\n",
                    addrs.len(),
                    searched
                );
                for a in addrs {
                    if let Some(addr) = a.as_u64() {
                        use std::fmt::Write;
                        let _ = writeln!(out, "  0x{addr:08x}");
                    }
                }
                Ok(Reply::text(out))
            }
            _ => Ok(Reply::text(format!(
                "No matches found (searched {searched} bytes)"
            ))),
        }
    }
}
