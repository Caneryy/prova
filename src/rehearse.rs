//! One rehearsal: pick the calls, run each on the old and the new code, compare.
use crate::calls::{self, Found};
use crate::explain::{self, Cause, Types};
use crate::fork::{Call, Fork, Overrides};
use crate::report::{Finding, Report, Status};
use sha2::{Digest, Sha256};
use soroban_env_host::xdr::{Hash, LedgerKey, ScAddress, ScVal};
use std::{collections::BTreeSet, rc::Rc};

#[derive(Default)]
pub struct Options {
    pub id: String,
    pub network: String,
    pub new: Vec<u8>,
    /// Compare with this code instead of what the network runs now.
    pub baseline: Option<Vec<u8>>,
    pub dependent: Vec<String>,
    /// Other contracts to run with different code on both sides.
    pub assume: Vec<(String, Vec<u8>)>,
    /// NAME or NAME:ARG,ARG
    pub call: Vec<String>,
    pub after_upgrade: Vec<String>,
    pub replay: usize,
    pub ledgers: u32,
    pub strict: bool,
    pub title: String,
}

pub fn address(s: &str) -> Result<ScAddress, String> {
    match s.parse() {
        Ok(a @ ScAddress::Contract(_)) => Ok(a),
        _ => Err(format!("{s} is not a contract address")),
    }
}

pub fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn uploaded(fork: &Fork, hash: &str) -> Result<Vec<u8>, String> {
    let h: [u8; 32] = hex::decode(hash).ok().and_then(|v| v.try_into().ok()).ok_or("bad code hash")?;
    fork.wasm_by_hash(Hash(h))
}

pub fn default_rpc(network: &str) -> Result<&'static str, String> {
    match network {
        "mainnet" => Ok("https://mainnet.sorobanrpc.com"),
        "testnet" => Ok("https://soroban-testnet.stellar.org"),
        n => Err(format!("unknown network {n}, use mainnet or testnet, or pass --rpc-url")),
    }
}

/// Compares every call it can find. `say` gets stages, `step` gets each finished call.
pub fn rehearse(fork: &Rc<Fork>, c: &Options, say: &dyn Fn(&str), step: &dyn Fn(usize, usize, &Finding)) -> Result<(Report, Found), String> {
    let id = address(&c.id)?;
    let new = c.new.clone();
    if !new.starts_with(b"\0asm") {
        return Err("the new code is not a WASM file".into());
    }
    say("Reading the code that runs now");
    let ids = std::iter::once(&c.id).chain(&c.dependent).map(|s| address(s)).collect::<Result<Vec<_>, _>>()?;
    fork.prefetch_code(&ids)?;
    let live = fork.live_wasm(&id)?.ok_or("this is a built-in asset contract, it has no code to upgrade")?;
    let old = c.baseline.clone().unwrap_or(live);

    let mut before = Overrides::new();
    for (i, w) in &c.assume {
        before.insert(address(i)?, w.clone());
    }
    let mut after = before.clone();
    before.insert(id.clone(), old.clone());
    after.insert(id.clone(), new.clone());
    let (before, after) = (Rc::new(before), Rc::new(after));

    let setup = c.after_upgrade.iter().map(|s| calls::parse(&id, s)).collect::<Result<Vec<_>, _>>()?;

    let mut plan: Vec<(Call, String)> = calls::argument_free(&id, &old).into_iter().map(|c| (c, "argument-free function".into())).collect();
    for t in &c.call {
        plan.push((calls::parse(&id, t)?, "named by hand".into()));
    }
    let mut dependents = BTreeSet::new();
    for d in &c.dependent {
        let d = address(d)?;
        let w = match before.get(&d) {
            Some(w) => w.clone(),
            None => fork.live_wasm(&d)?.ok_or("a dependent cannot be a built-in asset contract")?,
        };
        plan.extend(calls::argument_free(&d, &w).into_iter().map(|c| (c, "dependent contract".into())));
        dependents.insert(d.to_string());
    }
    say("Reading recent transactions");
    let found = calls::recent(fork, &id, c.ledgers, c.replay)?;
    for r in &found.replays {
        if r.call.contract != id {
            dependents.insert(r.call.contract.to_string());
        }
        plan.push((r.call.clone(), format!("transaction {}", r.tx)));
    }

    plan.extend(calls::by_address(&id, &old, &found.replays).into_iter().map(|c| (c, "address from recent traffic".into())));

    // Dropping a function on purpose is listed in the report. It is a break only if someone really calls it.
    let kept: BTreeSet<String> = calls::functions(&new).iter().map(|f| f.name.to_string()).collect();
    plan.retain(|(c, source)| {
        let probe = source == "argument-free function" || source == "address from recent traffic";
        c.contract != id || !probe || kept.contains(&c.function)
    });
    let mut once = std::collections::HashSet::new();
    plan.retain(|(c, _)| once.insert(c.clone()));

    let (so, sn) = (Types::read(&old), Types::read(&new));
    let mut reads: BTreeSet<LedgerKey> = BTreeSet::new();
    let mut findings = vec![];
    let mut setup_error = None;
    if !setup.is_empty() {
        let o = fork.run(&after, &setup)?;
        if let Err(e) = &o.result {
            setup_error = Some(format!("{e}: {:?}", explain::from_events(&o.events, e)));
        }
    }
    let total = plan.len();
    for (call, source) in plan {
        let a = fork.run(&before, std::slice::from_ref(&call))?;
        let mut steps = setup.clone();
        steps.push(call.clone());
        let b = fork.run(&after, &steps)?;
        reads.extend(a.reads.iter().chain(&b.reads).cloned());
        let (status, cause) = match (&a.result, &b.result) {
            (Ok(x), Ok(y)) if x == y => (Status::Same, None),
            (Ok(_), Ok(_)) => {
                // The old code read an entry the new code cannot look up. It is lost data only if
                // hiding that entry from the old code gives the new answer. Otherwise something else changed too.
                let mut cause = None;
                let mut hidden = vec![];
                for k in &a.reads {
                    let instance = matches!(k, LedgerKey::ContractData(d) if d.key == ScVal::LedgerKeyContractInstance);
                    let lost = explain::stale_entries(fork, &id, std::slice::from_ref(k), &so, &sn).into_iter().find(|c| matches!(c, Cause::LostEntry { .. }));
                    if !instance && lost.is_some() {
                        hidden.push(k.clone());
                        cause = cause.or(lost);
                    }
                }
                let same = !hidden.is_empty() && fork.run_without(&before, std::slice::from_ref(&call), hidden)?.result == b.result;
                (if same { Status::Lost } else { Status::Changed }, cause)
            }
            (Err(_), Err(_)) => (Status::Inconclusive, None),
            (Err(_), Ok(_)) => (Status::Fixed, None),
            (Ok(_), Err(e)) => {
                let event = explain::from_events(&b.events, e);
                let stale = explain::stale_entries(fork, &id, &b.reads, &so, &sn);
                let cause = match event {
                    Cause::Other { .. } => stale.into_iter().next().unwrap_or(event),
                    c => c,
                };
                (Status::Broken, Some(cause))
            }
        };
        let text = |r: &Result<ScVal, String>| match r {
            Ok(v) => explain::show(v),
            Err(e) => e.clone(),
        };
        findings.push(Finding {
            contract: call.contract.to_string(),
            function: call.function,
            args: call.args.iter().map(explain::show).collect(),
            source,
            status,
            before: text(&a.result),
            after: text(&b.result),
            cause,
        });
        step(findings.len(), total, findings.last().unwrap());
    }

    reads.extend(found.touched.iter().cloned());
    let all: Vec<LedgerKey> = reads.iter().cloned().collect();
    let stale_entries = explain::stale_entries(fork, &id, &all, &so, &sn);
    let seq = fork.ledger.sequence_number;
    let mut archived = 0;
    let mut data_entries = 0;
    for k in &all {
        if let (LedgerKey::ContractData(_), Some((_, live))) = (k, fork.get(k)?) {
            data_entries += 1;
            archived += live.is_some_and(|l| l < seq) as usize;
        }
    }
    let tried: BTreeSet<_> = findings
        .iter()
        .filter(|f| f.contract == c.id && f.status != Status::Inconclusive)
        .map(|f| f.function.clone())
        .collect();
    let names: BTreeSet<String> = calls::functions(&old).iter().map(|f| f.name.to_string()).filter(|n| !n.starts_with("__")).collect();
    let sha = |w: &[u8]| hex::encode(Sha256::digest(w));
    let report = Report {
        title: c.title.clone(),
        contract: c.id.clone(),
        network: c.network.clone(),
        strict: c.strict,
        ledger: seq,
        rehearsed_at: fork.ledger.timestamp,
        old_hash: sha(&old),
        new_hash: sha(&new),
        assumed: c.assume.iter().map(|(i, w)| format!("{i}={}", sha(w))).collect(),
        after_upgrade: c.after_upgrade.clone(),
        setup_error,
        type_changes: explain::type_changes(&so, &sn),
        removed_functions: names.difference(&kept).cloned().collect(),
        stale_entries,
        functions_total: names.len(),
        untested: names.difference(&tried).cloned().collect(),
        dependents: dependents.into_iter().collect(),
        data_entries,
        archived,
        transactions_seen: found.transactions_seen,
        replayed: found.replays.len(),
        replay_truncated: found.truncated,
        findings,
    };
    Ok((report, found))
}
