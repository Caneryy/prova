//! The other direction: not "what does my upgrade break", but "did somebody else's upgrade break me, or will one".
use crate::calls::{self, Change};
use crate::explain::Types;
use crate::fork::{instance_key, Call, Fork, Overrides};
use crate::gate;
use crate::rehearse::{address, compare, uploaded};
use crate::report::{Finding, Status};
use serde::Serialize;
use soroban_env_host::xdr::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

#[derive(Default)]
pub struct WatchOptions {
    pub id: String,
    pub network: String,
    pub call: Vec<String>,
    /// Run these contracts with other code, yours included, to look back at a past moment.
    pub assume: Vec<(String, Vec<u8>)>,
    /// Upgrades to test instead of looking them up. Needed for saved data, which has no history.
    pub changes: Vec<Change>,
    pub replay: usize,
}

#[derive(Serialize, Clone)]
pub struct Tested {
    #[serde(flatten)]
    pub change: Change,
    pub findings: Vec<Finding>,
    /// Broken by this upgrade, and still failing with the code of today.
    pub still: usize,
    /// Why this one could not be tested.
    pub gap: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct Waiting {
    pub contract: String,
    pub gate: String,
    pub number: u32,
    pub ready_at: u64,
    pub approvals: usize,
    pub needed: u64,
    pub findings: Vec<Finding>,
    pub gap: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct Dependency {
    pub contract: String,
    /// Our functions that reach it. Empty when its address is only stored.
    pub reached_by: Vec<String>,
    /// Built into the network, such as an issued asset. Nobody can upgrade it.
    pub fixed: bool,
}

#[derive(Serialize)]
pub struct WatchReport {
    pub contract: String,
    pub network: String,
    pub ledger: u32,
    pub now: u64,
    /// Calls that work today, and calls tried.
    pub working: usize,
    pub tried: usize,
    pub untested: Vec<String>,
    pub dependencies: Vec<Dependency>,
    pub changed: Vec<Tested>,
    pub waiting: Vec<Waiting>,
}

const MOST: usize = 20;

pub fn watch(fork: &Rc<Fork>, o: &WatchOptions, say: &dyn Fn(&str)) -> Result<WatchReport, String> {
    let id = address(&o.id)?;
    say("Reading your contract");
    fork.prefetch_code(std::slice::from_ref(&id))?;
    let mut now = Overrides::new();
    for (i, w) in &o.assume {
        now.insert(address(i)?, w.clone());
    }
    let now = Rc::new(now);
    let code = match now.get(&id) {
        Some(w) => w.clone(),
        None => fork.live_wasm(&id)?.ok_or("this is a built-in asset contract. It calls nobody")?,
    };
    let found = if fork.saved.is_some() { Default::default() } else { calls::recent(fork, &id, 17280, o.replay)? };
    let mut mine = calls::argument_free(&id, &code);
    for t in &o.call {
        mine.push(calls::parse(&id, t)?);
    }
    mine.extend(found.replays.iter().filter(|r| r.call.contract == id).map(|r| r.call.clone()));
    mine.extend(calls::by_address(&id, &code, &found.replays));
    let mut once = HashSet::new();
    mine.retain(|c| once.insert(c.clone()));

    say("Finding the contracts yours depends on");
    let mut reached: BTreeMap<ScAddress, BTreeSet<String>> = BTreeMap::new();
    for a in stored_contracts(fork, &id)? {
        reached.entry(a).or_default();
    }
    let (mut working, mut tried) = (0, BTreeSet::new());
    for c in &mine {
        let r = fork.run(&now, std::slice::from_ref(c))?;
        if r.result.is_ok() {
            working += 1;
            tried.insert(c.function.clone());
        }
        for k in r.reads {
            if let LedgerKey::ContractData(d) = k {
                if d.key == ScVal::LedgerKeyContractInstance && d.contract != id {
                    reached.entry(d.contract).or_default().insert(c.function.clone());
                }
            }
        }
    }
    reached.remove(&id);
    let mut all: Vec<_> = reached.into_iter().collect();
    all.sort_by_key(|(_, by)| by.is_empty());
    all.truncate(MOST);
    let ids: Vec<ScAddress> = all.iter().map(|(a, _)| a.clone()).collect();
    fork.prefetch_code(&ids)?;
    let mut dependencies = vec![];
    let mut open = vec![];
    for (a, by) in all {
        // An address in storage may be gone, or belong to a contract of another network.
        let Ok(live) = fork.live_wasm(&a) else { continue };
        if live.is_some() {
            open.push(a.clone());
        }
        dependencies.push(Dependency { contract: a.to_string(), reached_by: by.into_iter().collect(), fixed: live.is_none() });
    }

    say("Looking for their upgrades of the last week");
    let changes = if o.changes.is_empty() && fork.saved.is_none() { calls::upgrades(fork, &open, false)? } else { o.changes.clone() };
    let mut changed = vec![];
    for (n, c) in changes.iter().take(MOST).enumerate() {
        say(&format!("Testing upgrade {} of {} against your contract", n + 1, changes.len().min(MOST)));
        changed.push(test(fork, &now, c, &mine)?);
    }

    say("Looking for upgrades that wait for approval");
    let mut waiting = vec![];
    let mut seen = HashSet::new();
    for a in open.iter().chain([&id]) {
        for g in stored_contracts(fork, a)? {
            if fork.saved.is_some() || !seen.insert(g.clone()) {
                continue;
            }
            let Ok(Some(w)) = fork.live_wasm(&g) else { continue };
            let names: BTreeSet<String> = calls::functions(&w).iter().map(|f| f.name.to_string()).collect();
            if !["propose", "approve", "apply", "rules", "proposal"].iter().all(|n| names.contains(*n)) {
                continue;
            }
            waiting.extend(proposals(fork, &now, &g, &open, &mine)?);
        }
    }
    let names = calls::functions(&code).iter().map(|f| f.name.to_string()).filter(|n| !n.starts_with("__")).collect::<BTreeSet<_>>();
    Ok(WatchReport {
        contract: o.id.clone(),
        network: o.network.clone(),
        ledger: fork.ledger.sequence_number,
        now: fork.ledger.timestamp,
        working,
        tried: mine.len(),
        untested: names.difference(&tried).cloned().collect(),
        dependencies,
        changed,
        waiting,
    })
}

/// Contracts whose address this contract keeps in its instance storage.
fn stored_contracts(fork: &Fork, id: &ScAddress) -> Result<Vec<ScAddress>, String> {
    let Some((LedgerEntry { data: LedgerEntryData::ContractData(ContractDataEntry { val: ScVal::ContractInstance(i), .. }), .. }, _)) = fork.get(&instance_key(id))? else {
        return Ok(vec![]);
    };
    fn walk(v: &ScVal, out: &mut Vec<ScAddress>) {
        match v {
            ScVal::Address(a @ ScAddress::Contract(_)) => out.push(a.clone()),
            ScVal::Vec(Some(v)) => v.iter().for_each(|v| walk(v, out)),
            ScVal::Map(Some(m)) => m.iter().for_each(|e| {
                walk(&e.key, out);
                walk(&e.val, out)
            }),
            _ => {}
        }
    }
    let mut out = vec![];
    for e in i.storage.iter().flat_map(|m| m.iter()) {
        walk(&e.key, &mut out);
        walk(&e.val, &mut out);
    }
    Ok(out)
}

fn test(fork: &Rc<Fork>, now: &Rc<Overrides>, c: &Change, mine: &[Call]) -> Result<Tested, String> {
    let (old, new) = match (uploaded(fork, &c.old), uploaded(fork, &c.new)) {
        (Ok(a), Ok(b)) => (a, b),
        (a, b) => return Ok(Tested { change: c.clone(), findings: vec![], still: 0, gap: Some(a.err().or(b.err()).unwrap_or_default()) }),
    };
    let id = address(&c.contract)?;
    let types = [(id.clone(), Types::read(&old), Types::read(&new))];
    let with = |w: Vec<u8>| {
        let mut o = (**now).clone();
        o.insert(id.clone(), w);
        Rc::new(o)
    };
    let (before, after) = (with(old), with(new));
    let (mut findings, mut still) = (vec![], 0);
    for call in mine {
        let (f, _, _) = compare(fork, &before, &after, &[], call.clone(), "your contract".into(), &types)?;
        if f.status == Status::Broken && fork.run(now, std::slice::from_ref(call))?.result.is_err() {
            still += 1;
        }
        findings.push(f);
    }
    Ok(Tested { change: c.clone(), findings, still, gap: None })
}

fn proposals(fork: &Rc<Fork>, now: &Rc<Overrides>, g: &ScAddress, open: &[ScAddress], mine: &[Call]) -> Result<Vec<Waiting>, String> {
    let Ok(rules) = gate::gate(fork, &g.to_string()) else { return Ok(vec![]) };
    let mut out = vec![];
    for n in (1..=rules.count).rev().take(MOST) {
        let Ok(p) = gate::proposal(fork, &rules.id, n) else { continue };
        let theirs = p.steps.iter().find(|s| s.after.is_some() && open.iter().any(|a| a.to_string() == s.contract));
        let (Some(step), true) = (theirs, p.state == "open" && p.expires_at > fork.ledger.timestamp) else { continue };
        let moved = p.steps.iter().any(|s| s.before.is_some() && s.before != s.live);
        let steps: Vec<Call> = p.steps.iter().map(|s| s.call.clone()).collect();
        let dry = if moved {
            Err("It no longer fits the code that runs, so the Gate will refuse it.".to_string())
        } else {
            fork.run(now, &steps)?.result.map_err(|e| format!("Its steps do not run today: {e}"))
        };
        let mut findings = vec![];
        if dry.is_ok() {
            for call in mine {
                findings.push(compare(fork, now, now, &steps, call.clone(), "your contract".into(), &[])?.0);
            }
        }
        out.push(Waiting {
            contract: step.contract.clone(),
            gate: rules.id.clone(),
            number: n,
            ready_at: p.ready_at,
            approvals: p.approvals.len(),
            needed: rules.approvals,
            findings,
            gap: dry.err(),
        });
    }
    Ok(out)
}

fn hurt(f: &[Finding]) -> usize {
    f.iter().filter(|f| f.bad()).count()
}

impl WatchReport {
    /// 1: something you depend on breaks you, now or soon. 2: no call of yours could be tested.
    pub fn exit_code(&self) -> i32 {
        let soon = self.waiting.iter().any(|w| hurt(&w.findings) > 0);
        let now = self.changed.iter().any(|c| c.still > 0 || c.findings.iter().any(|f| f.bad() && f.status != Status::Broken));
        match (soon || now, self.working) {
            (true, _) => 1,
            (_, 0) => 2,
            _ => 0,
        }
    }

    pub fn verdict(&self) -> String {
        let calls = |n: usize| if n == 1 { "1 call of yours".to_string() } else { format!("{n} calls of yours") };
        let still = self.changed.iter().map(|c| c.still).max().unwrap_or(0);
        let other = self.changed.iter().map(|c| hurt(&c.findings)).max().unwrap_or(0);
        let soon = self.waiting.iter().map(|w| hurt(&w.findings)).max().unwrap_or(0);
        if still > 0 {
            format!("Somebody else's upgrade broke {}", calls(still))
        } else if soon > 0 {
            format!("A waiting upgrade would break {}", calls(soon))
        } else if self.exit_code() == 1 {
            format!("Somebody else's upgrade changed {}", calls(other))
        } else if self.working == 0 {
            "No call of yours could be tested".into()
        } else if !self.dependencies.iter().any(|d| !d.fixed) {
            "Nothing your contract was seen to use can be upgraded".into()
        } else if self.changed.is_empty() && !self.waiting.is_empty() {
            "An upgrade is waiting, and no break was found".into()
        } else if self.changed.is_empty() {
            "Nothing you depend on changed in the last week".into()
        } else {
            "What you depend on changed, and no break was found".into()
        }
    }

    pub fn json(&self) -> serde_json::Value {
        let mut v = serde_json::to_value(self).unwrap();
        v["verdict"] = self.verdict().into();
        v["exit"] = self.exit_code().into();
        let why = |out: &mut serde_json::Value, f: &[Finding]| {
            for (f, o) in f.iter().zip(out.as_array_mut().unwrap()) {
                o["why"] = f.cause.as_ref().map(|c| c.text()).into();
                o["bad"] = f.bad().into();
            }
        };
        for (i, c) in self.changed.iter().enumerate() {
            why(&mut v["changed"][i]["findings"], &c.findings);
        }
        for (i, w) in self.waiting.iter().enumerate() {
            why(&mut v["waiting"][i]["findings"], &w.findings);
        }
        v
    }

    pub fn text(&self) -> String {
        let mut s = format!("{}\n{} on {} at ledger {}\n{} of {} calls work today\n", self.verdict(), self.contract, self.network, self.ledger, self.working, self.tried);
        s += "\nIt depends on:\n";
        if self.dependencies.is_empty() {
            s += "  nothing these calls reached\n";
        }
        for d in &self.dependencies {
            let how = if d.reached_by.is_empty() { "address stored".into() } else { format!("reached by {}", d.reached_by.join(", ")) };
            s += &format!("  {}  {how}{}\n", d.contract, if d.fixed { ", built in, cannot be upgraded" } else { "" });
        }
        let lines = |f: &[Finding]| {
            f.iter().filter(|f| f.bad()).map(|f| format!("    BREAKS {}: {}\n", f.function, f.cause.as_ref().map(|c| c.text()).unwrap_or_default())).collect::<String>()
        };
        for c in &self.changed {
            s += &format!("\nUpgraded at {}: {}\n", c.change.at, c.change.contract);
            s += &match (&c.gap, hurt(&c.findings)) {
                (Some(g), _) => format!("    not tested: {g}\n"),
                (_, 0) => "    no break found in your calls\n".into(),
                (_, _) => {
                    format!("{}{}", lines(&c.findings), if c.still == 0 && c.findings.iter().any(|f| f.status == Status::Broken) { "    It works again today.\n" } else { "" })
                }
            };
        }
        for w in &self.waiting {
            s += &format!("\nWaiting in Gate {}, proposal {}, {} of {} approvals: {}\n", w.gate, w.number, w.approvals, w.needed, w.contract);
            s += &match (&w.gap, hurt(&w.findings)) {
                (Some(g), _) => format!("    not tested: {g}\n"),
                (_, 0) => "    no break found in your calls\n".into(),
                _ => lines(&w.findings),
            };
        }
        if !self.untested.is_empty() {
            s += &format!("\nNot tested: {}\n", self.untested.join(", "));
        }
        s
    }
}

/// Reads ID=OLD..NEW, or ID=OLD..NEW@TIME.
pub fn parse_change(s: &str) -> Result<Change, String> {
    let bad = || format!("{s} should be ID=OLDHASH..NEWHASH");
    let (id, rest) = s.split_once('=').ok_or_else(bad)?;
    let (codes, at) = rest.split_once('@').unwrap_or((rest, "a time you named"));
    let (old, new) = codes.split_once("..").ok_or_else(bad)?;
    address(id)?;
    Ok(Change { contract: id.into(), old: old.into(), new: new.into(), at: at.into() })
}
