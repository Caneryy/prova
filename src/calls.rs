//! Finds calls worth rehearsing: argument-free functions, and what people really called.
use crate::fork::{Call, Fork};
use serde_json::json;
use soroban_env_host::xdr::*;
use std::collections::{BTreeSet, HashMap};

pub fn functions(wasm: &[u8]) -> Vec<ScSpecFunctionV0> {
    let spec = soroban_spec::read::from_wasm(wasm).unwrap_or_default();
    spec.into_iter().filter_map(|e| if let ScSpecEntry::FunctionV0(f) = e { Some(f) } else { None }).collect()
}

pub fn argument_free(id: &ScAddress, wasm: &[u8]) -> Vec<Call> {
    functions(wasm)
        .iter()
        .filter(|f| f.inputs.is_empty() && !f.name.to_string().starts_with("__"))
        .map(|f| Call { contract: id.clone(), function: f.name.to_string(), args: vec![] })
        .collect()
}

pub struct Replay {
    pub call: Call,
    pub tx: String,
}

#[derive(Default)]
pub struct Found {
    pub replays: Vec<Replay>,
    /// Keys those transactions declared, read or not.
    pub touched: Vec<LedgerKey>,
    pub transactions_seen: usize,
    /// The search stopped before covering the whole window.
    pub truncated: bool,
}

/// Recent transactions in which `id` emitted an event. The outermost call is kept, so a
/// transaction that reaches `id` through another contract rehearses that contract too.
pub fn recent(fork: &Fork, id: &ScAddress, ledgers: u32, limit: usize) -> Result<Found, String> {
    let mut found = Found::default();
    if let Some(s) = &fork.saved {
        for r in &s.replays {
            let args = r.args.iter().map(|a| ScVal::from_xdr_base64(a, Limits::none())).collect::<Result<_, _>>();
            let call = Call { contract: r.contract.parse().map_err(|_| "bad contract in saved state")?, function: r.function.clone(), args: args.map_err(|e| e.to_string())? };
            found.replays.push(Replay { call, tx: r.tx.clone() });
        }
        found.transactions_seen = s.transactions_seen;
        found.truncated = s.truncated;
        found.touched = fork.keys();
        return Ok(found);
    }
    if limit == 0 {
        return Ok(found);
    }
    let health = fork.rpc.call("getHealth", json!({}))?;
    let oldest = health["oldestLedger"].as_u64().unwrap_or(0) as u32 + 100;
    let latest = fork.ledger.sequence_number;
    let mut hashes: Vec<String> = vec![];
    let mut seen = BTreeSet::new();
    // Newest windows first, so a busy contract is rehearsed with its latest traffic.
    let mut end = latest;
    let stop = latest.saturating_sub(ledgers).max(oldest);
    let mut pages = 0;
    while end > stop && hashes.len() < limit * 6 && pages < 60 {
        let start = end.saturating_sub(2000).max(stop);
        let r = fork.rpc.call(
            "getEvents",
            json!({
                "startLedger": start, "endLedger": end,
                "filters": [{"type": "contract", "contractIds": [id.to_string()]}],
                "pagination": {"limit": 1000}
            }),
        )?;
        pages += 1;
        for e in r["events"].as_array().into_iter().flatten().rev() {
            let h = e["txHash"].as_str().unwrap_or("").to_string();
            if e["inSuccessfulContractCall"].as_bool() != Some(false) && seen.insert(h.clone()) {
                hashes.push(h);
            }
        }
        end = start;
    }
    found.transactions_seen = hashes.len();
    found.truncated = end > stop;
    let mut per_fn: HashMap<(ScAddress, String), usize> = HashMap::new();
    let mut footprints: BTreeSet<LedgerKey> = BTreeSet::new();
    for h in hashes {
        if found.replays.len() >= limit {
            found.truncated = true;
            break;
        }
        let t = fork.rpc.call("getTransaction", json!({ "hash": h }))?;
        let Some(env) = t["envelopeXdr"].as_str().and_then(|x| TransactionEnvelope::from_xdr_base64(x, Limits::none()).ok()) else { continue };
        let tx = match env {
            TransactionEnvelope::Tx(t) => t.tx,
            TransactionEnvelope::TxFeeBump(f) => match f.tx.inner_tx {
                FeeBumpTransactionInnerTx::Tx(t) => t.tx,
            },
            _ => continue,
        };
        for op in tx.operations.iter() {
            let OperationBody::InvokeHostFunction(o) = &op.body else { continue };
            let HostFunction::InvokeContract(i) = &o.host_function else { continue };
            let function = i.function_name.to_string();
            let n = per_fn.entry((i.contract_address.clone(), function.clone())).or_default();
            if *n >= 3 {
                continue;
            }
            *n += 1;
            if let TransactionExt::V1(d) = &tx.ext {
                footprints.extend(d.resources.footprint.read_only.iter().cloned());
                footprints.extend(d.resources.footprint.read_write.iter().cloned());
            }
            let call = Call { contract: i.contract_address.clone(), function, args: i.args.to_vec() };
            found.replays.push(Replay { call, tx: h.clone() });
        }
    }
    found.touched = footprints.into_iter().collect();
    fork.prefetch(&found.touched)?;
    Ok(found)
}

/// Functions that take one address, called with addresses seen in recent traffic.
pub fn by_address(id: &ScAddress, wasm: &[u8], replays: &[Replay]) -> Vec<Call> {
    let mut seen: Vec<ScVal> = vec![];
    for r in replays.iter().filter(|r| r.call.contract == *id) {
        for a in &r.call.args {
            if matches!(a, ScVal::Address(_)) && !seen.contains(a) && seen.len() < 3 {
                seen.push(a.clone());
            }
        }
    }
    let mut out = vec![];
    for f in functions(wasm) {
        let name = f.name.to_string();
        if f.inputs.len() == 1 && f.inputs[0].type_ == ScSpecTypeDef::Address && !name.starts_with("__") {
            out.extend(seen.iter().map(|a| Call { contract: id.clone(), function: name.clone(), args: vec![a.clone()] }));
        }
    }
    out
}

/// Parses NAME or NAME:ARG,ARG. An argument is an address (G... or C...) or a base64 XDR value.
pub fn parse(id: &ScAddress, text: &str) -> Result<Call, String> {
    let (f, args) = text.split_once(':').unwrap_or((text, ""));
    let args = args
        .split(',')
        .filter(|x| !x.is_empty())
        .map(|x| match x.parse::<ScAddress>() {
            Ok(a) => Ok(ScVal::Address(a)),
            Err(_) => ScVal::from_xdr_base64(x, Limits::none()).map_err(|_| format!("{x} is neither an address nor a base64 XDR value")),
        })
        .collect::<Result<_, _>>()?;
    Ok(Call { contract: id.clone(), function: f.into(), args })
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct Change {
    pub contract: String,
    pub old: String,
    pub new: String,
    pub at: String,
}

/// Upgrades of these contracts that changed their code, newest first, as far back as the RPC remembers.
pub fn upgrades(fork: &Fork, ids: &[ScAddress], first_only: bool) -> Result<Vec<Change>, String> {
    let mut out = vec![];
    if ids.is_empty() {
        return Ok(out);
    }
    let health = fork.rpc.call("getHealth", json!({}))?;
    let oldest = health["oldestLedger"].as_u64().unwrap_or(0) as u32 + 100;
    let mut end = fork.ledger.sequence_number;
    // One filter holds five contracts, one request five filters.
    let filters: Vec<_> = ids.iter().take(25).map(|a| a.to_string()).collect::<Vec<_>>().chunks(5).map(|c| json!({"type": "system", "contractIds": c})).collect();
    while end > oldest {
        let start = end.saturating_sub(9000).max(oldest);
        let r = fork.rpc.call("getEvents", json!({ "startLedger": start, "endLedger": end, "filters": filters, "pagination": {"limit": 1000} }))?;
        for e in r["events"].as_array().into_iter().flatten().rev() {
            let topics: Vec<ScVal> = e["topic"].as_array().into_iter().flatten().filter_map(|t| ScVal::from_xdr_base64(t.as_str()?, Limits::none()).ok()).collect();
            let [ScVal::Symbol(name), a, b] = &topics[..] else { continue };
            if name.to_string() != "executable_update" {
                continue;
            }
            if let (Some(old), Some(new)) = (wasm_hash(a), wasm_hash(b)) {
                if old != new {
                    let text = |k: &str| e[k].as_str().unwrap_or("").to_string();
                    out.push(Change { contract: text("contractId"), old, new, at: text("ledgerClosedAt") });
                    if first_only {
                        return Ok(out);
                    }
                }
            }
        }
        end = start;
    }
    Ok(out)
}

/// The newest upgrade that changed this contract's code, as (old hash, new hash, time), from RPC history.
pub fn last_upgrade(fork: &Fork, id: &ScAddress) -> Result<(String, String, String), String> {
    let c = upgrades(fork, std::slice::from_ref(id), true)?.pop().ok_or("no upgrade of this contract in the history this RPC keeps (about 7 days)")?;
    Ok((c.old, c.new, c.at))
}

fn wasm_hash(v: &ScVal) -> Option<String> {
    let ScVal::Vec(Some(v)) = v else { return None };
    match v.get(1) {
        Some(ScVal::Bytes(b)) if b.len() == 32 => Some(hex::encode(b.as_slice())),
        _ => None,
    }
}
