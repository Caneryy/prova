//! Minimal Stellar RPC client: retries on rate limits, paces requests, never writes to the network.
use serde_json::{json, Value};
use soroban_sdk::xdr::{LedgerEntry, LedgerEntryData, LedgerEntryExt, LedgerKey, Limits, ReadXdr, WriteXdr};
use std::{thread::sleep, time::Duration};

pub type Entry = (LedgerEntry, Option<u32>);

pub struct Rpc {
    pub url: String,
}

impl Rpc {
    pub fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let mut last = String::new();
        for attempt in 0..6u64 {
            match ureq::post(&self.url).timeout(Duration::from_secs(60)).send_json(&body) {
                Ok(r) => {
                    let v: Value = r.into_json().map_err(|e| e.to_string())?;
                    if let Some(e) = v.get("error") {
                        return Err(format!("{method}: {}", e["message"].as_str().unwrap_or("RPC error")));
                    }
                    sleep(Duration::from_millis(120));
                    return Ok(v["result"].clone());
                }
                Err(ureq::Error::Status(code, _)) if code != 429 && code < 500 => {
                    return Err(format!("{method}: HTTP {code}"));
                }
                Err(e) => last = e.to_string(),
            }
            sleep(Duration::from_secs(2 * (attempt + 1)));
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
