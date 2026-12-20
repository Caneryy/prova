//! The same engine in a browser worker. JSON in, JSON lines out, no bindings generator.
use crate::{calls, fork::Fork, gate, plan::*, rehearse::*};
use serde_json::{json, Value};

#[link(wasm_import_module = "prova")]
extern "C" {
    /// Posts synchronously. Returns the status (0 when the network failed) and keeps the body for `take`.
    fn post(url: *const u8, url_len: usize, body: *const u8, body_len: usize, answer_len: *mut usize) -> u32;
    fn take(into: *mut u8);
    #[link_name = "pause"]
    fn wait(ms: u32);
    fn emit(text: *const u8, len: usize);
}

pub fn post_text(url: &str, body: &str) -> (u16, String) {
    let mut len = 0;
    unsafe {
        let code = post(url.as_ptr(), url.len(), body.as_ptr(), body.len(), &mut len);
        let mut v = vec![0u8; len];
        take(v.as_mut_ptr());
        (code as u16, String::from_utf8_lossy(&v).into_owned())
    }
}

pub mod transport {
    pub fn post(url: &str, body: &str) -> Result<(u16, String), String> {
        match super::post_text(url, body) {
            (0, _) => Err("the network request failed".into()),
            r => Ok(r),
        }
    }

    pub fn pause(ms: u32) {
        unsafe { super::wait(ms) }
    }
}

fn say(v: Value) {
    let s = v.to_string();
    unsafe { emit(s.as_ptr(), s.len()) }
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::leak(vec![0u8; len].into_boxed_slice()).as_mut_ptr()
}

/// # Safety
/// Both pointers come from `alloc` with exactly these lengths.
#[no_mangle]
pub unsafe extern "C" fn run(job: *mut u8, job_len: usize, wasm: *mut u8, wasm_len: usize) {
    std::panic::set_hook(Box::new(|p| say(json!({ "error": format!("the engine stopped: {p}") }))));
    let job = Vec::from_raw_parts(job, job_len, job_len);
    let wasm = Vec::from_raw_parts(wasm, wasm_len, wasm_len);
    if let Err(e) = start(&job, wasm) {
        say(json!({ "error": e }));
    }
}

fn start(job: &[u8], wasm: Vec<u8>) -> Result<(), String> {
    let j: Value = serde_json::from_slice(job).map_err(|e| e.to_string())?;
    let s = |k: &str| j[k].as_str().unwrap_or("").to_string();
    let list = |k: &str| j[k].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<_>>();
    let stage = |t: &str| say(json!({ "stage": t }));
    let mut o = Options {
        id: s("id"),
        network: s("network"),
        call: list("call"),
        dependent: list("dependent"),
        after_upgrade: list("after_upgrade"),
        keep: list("keep"),
        replay: j["replay"].as_u64().unwrap_or(15) as usize,
        ledgers: 17280,
        title: j["title"].as_str().unwrap_or("Rehearsed in the browser").into(),
        ..Default::default()
    };
    stage("Connecting to the network");
    let fork = match j["state"].as_str() {
        Some(t) => Fork::load(t)?,
        None => Fork::new(match j["rpc"].as_str() {
            Some(u) => u,
            None => default_rpc(&o.network)?,
        })?,
    };
    if let Some(s) = &fork.saved {
        o.network = s.network.clone();
    }
    let call = |n: usize, total: usize, f: &crate::report::Finding| say(json!({ "call": f, "why": f.cause.as_ref().map(|c| c.text()), "n": n, "total": total }));
    match j["kind"].as_str() {
        Some("gate") => {
            let g = gate::gate(&fork, &s("gate"))?;
            stage("Reading the proposals");
            // Newest first. A Gate with a long history shows its latest twenty.
            let all = (1..=g.count).rev().take(20).map(|i| gate::proposal(&fork, &g.id, i)).collect::<Result<Vec<_>, _>>()?;
            say(json!({ "done": { "gate": g, "proposals": all, "now": fork.ledger.timestamp } }));
            return Ok(());
        }
        Some("watch") => {
            let mut w = crate::watch::WatchOptions { id: o.id, network: o.network, call: o.call, replay: o.replay, ..Default::default() };
            for a in list("assume") {
                let (id, hash) = a.split_once('=').ok_or("assume needs ID=HASH")?;
                w.assume.push((id.into(), uploaded(&fork, hash)?));
            }
            w.changes = list("changed").iter().map(|c| crate::watch::parse_change(c)).collect::<Result<_, _>>()?;
            let r = crate::watch::watch(&fork, &w, &stage)?;
            say(json!({ "done": { "watch": r.json(), "text": r.text(), "exit": r.exit_code() } }));
            return Ok(());
        }
        Some("proposal") => {
            let p = gate::proposal(&fork, &s("gate"), j["number"].as_u64().unwrap_or(0) as u32)?;
            let (mut po, dry) = gate::plan(&fork, &p)?;
            if po.upgrades.is_empty() {
                return Err("this proposal upgrades nothing".into());
            }
            po.network = o.network;
            let r = rehearse_plan(&fork, &po, &stage, &call)?;
            say(json!({ "done": { "plan": r.json(), "dry": dry.err(), "text": r.text(), "exit": r.exit_code() } }));
            return Ok(());
        }
        Some("plan") => {
            let mut po = PlanOptions {
                atomic: j["atomic"] == true,
                network: o.network,
                dependent: o.dependent,
                ledgers: 17280,
                replay: j["replay"].as_u64().unwrap_or(0) as usize,
                ..Default::default()
            };
            // Uploaded files arrive as one block, each step says which part is its own.
            for u in j["upgrades"].as_array().into_iter().flatten() {
                let text = |k: &str| u[k].as_str().unwrap_or("");
                let at = |k: &str| u[k].as_u64().unwrap_or(0) as usize;
                let old = if text("old").is_empty() { None } else { Some(uploaded(&fork, text("old"))?) };
                let new = if text("hash").is_empty() { wasm.get(at("from")..at("to")).ok_or("a file is missing")?.to_vec() } else { uploaded(&fork, text("hash"))? };
                po.upgrades.push(Upgrade { id: text("id").into(), old, new });
            }
            let r = rehearse_plan(&fork, &po, &stage, &call)?;
            say(json!({ "done": { "plan": r.json(), "text": r.text(), "exit": r.exit_code() } }));
            return Ok(());
        }
        _ => {}
    }
    let id = address(&o.id)?;
    let hash = s("hash");
    o.new = if j["last"] == true {
        stage("Looking for the last upgrade");
        let (old, new, at) = calls::last_upgrade(&fork, &id)?;
        o.title = format!("The upgrade of {at}");
        o.baseline = Some(uploaded(&fork, &old)?);
        uploaded(&fork, &new)?
    } else if !hash.is_empty() {
        uploaded(&fork, &hash)?
    } else {
        wasm
    };
    if !s("baseline").is_empty() {
        o.baseline = Some(uploaded(&fork, &s("baseline"))?);
    }
    for a in list("assume") {
        let (id, hash) = a.split_once('=').ok_or("assume needs ID=HASH")?;
        o.assume.push((id.into(), uploaded(&fork, hash)?));
    }
    let (report, _) = rehearse(&fork, &o, &stage, &call)?;
    if j["full"] == true {
        say(json!({ "done": { "report": report.json(), "text": report.text(), "exit": report.exit_code(), "html": report.html() } }));
        return Ok(());
    }
    say(json!({ "done": { "verdict": report.verdict(), "failed": report.failed(), "html": report.html(), "fixes": report.fixes, "ledger": report.ledger } }));
    Ok(())
}
