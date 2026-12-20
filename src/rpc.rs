//! Minimal Stellar RPC client: retries on rate limits, paces requests, never writes to the network.
use serde_json::{json, Value};
use soroban_env_host::xdr::{LedgerEntry, LedgerEntryData, LedgerEntryExt, LedgerKey, Limits, ReadXdr, WriteXdr};

pub type Entry = (LedgerEntry, Option<u32>);

pub struct Rpc {
    pub url: String,
}

impl Rpc {
    pub fn new(url: &str) -> Self {
        Rpc { url: url.into() }
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let mut last = String::new();
        for attempt in 0..6u32 {
            match transport::post(&self.url, &body.to_string()) {
                Ok((200, text)) => {
                    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{method}: {e}"))?;
                    if let Some(e) = v.get("error") {
                        return Err(format!("{method}: {}", e["message"].as_str().unwrap_or("RPC error")));
                    }
                    transport::pause(120);
                    return Ok(v["result"].clone());
                }
                Ok((code, _)) if code != 429 && code < 500 => return Err(format!("{method}: HTTP {code}")),
                Ok((code, _)) => last = format!("HTTP {code}"),
                Err(e) => last = e,
            }
            transport::pause(2000 * (attempt + 1));
        }
        Err(format!("{method}: gave up after 6 attempts ({last})"))
    }

    /// Fetches up to 200 keys per request. Missing entries come back as `None`.
    pub fn entries(&self, keys: &[LedgerKey]) -> Result<Vec<(LedgerKey, Option<Entry>)>, String> {
        let mut out = vec![];
        for chunk in keys.chunks(200) {
            let b64: Vec<String> = chunk.iter().map(|k| k.to_xdr_base64(Limits::none()).unwrap()).collect();
            let r = self.call("getLedgerEntries", json!({ "keys": b64 }))?;
            let mut found = std::collections::HashMap::new();
            for e in r["entries"].as_array().into_iter().flatten() {
                let data = LedgerEntryData::from_xdr_base64(e["xdr"].as_str().unwrap_or(""), Limits::none())
                    .map_err(|e| format!("bad ledger entry: {e}"))?;
                let entry = LedgerEntry {
                    last_modified_ledger_seq: e["lastModifiedLedgerSeq"].as_u64().unwrap_or(0) as u32,
                    data,
                    ext: LedgerEntryExt::V0,
                };
                let live = e["liveUntilLedgerSeq"].as_u64().map(|x| x as u32);
                found.insert(e["key"].as_str().unwrap_or("").to_string(), (entry, live));
            }
            for (k, b) in chunk.iter().zip(&b64) {
                out.push((k.clone(), found.remove(b)));
            }
        }
        Ok(out)
    }
}

#[cfg(target_family = "wasm")]
use crate::web::transport;

#[cfg(not(target_family = "wasm"))]
mod transport {
    use std::time::Duration;

    pub fn post(url: &str, body: &str) -> Result<(u16, String), String> {
        let sent = ureq::post(url).timeout(Duration::from_secs(60)).set("content-type", "application/json").send_string(body);
        match sent {
            Ok(r) => Ok((200, r.into_string().map_err(|e| e.to_string())?)),
            Err(ureq::Error::Status(code, _)) => Ok((code, String::new())),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn pause(ms: u32) {
        std::thread::sleep(Duration::from_millis(ms.into()));
    }
}
