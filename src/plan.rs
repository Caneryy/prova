//! Several upgrades that belong together: do they work, and does the order matter?
use crate::calls;
use crate::explain::Types;
use crate::fork::{Call, Fork, Overrides};
use crate::rehearse::{address, compare};
use crate::report::{Finding, Status};
use serde::Serialize;
use sha2::{Digest, Sha256};
use soroban_env_host::xdr::{LedgerKey, ScAddress};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

pub struct Upgrade {
    pub id: String,
    /// Compare with this code instead of what the network runs now.
    pub old: Option<Vec<u8>>,
    pub new: Vec<u8>,
}

#[derive(Default)]
pub struct PlanOptions {
    pub upgrades: Vec<Upgrade>,
    pub dependent: Vec<String>,
    /// Calls to make after the upgrades, such as a migration.
    pub then: Vec<Call>,
    pub replay: usize,
    pub ledgers: u32,
    pub network: String,
    pub title: String,
    /// The plan runs in one transaction, so nobody ever sees a state in between.
    pub atomic: bool,
    /// The exact calls that carry the plan out. With these, the end state is reached by making
    /// the calls on live code instead of by swapping code.
    pub steps: Option<Vec<Call>>,
}

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// Calls break even with every upgrade in place.
    Breaks,
    /// The given order never breaks a call.
    AnyStep,
    /// The given order breaks calls on the way, another one does not.
    OtherOrder,
    /// Calls break on the way in every order tried.
    OneTransaction,
    Nothing,
}

#[derive(Serialize)]
pub struct Stage {
    /// The contract upgraded at this point.
    pub contract: String,
    pub broken: Vec<Finding>,
}

#[derive(Serialize)]
pub struct Part {
    pub contract: String,
    pub old_hash: String,
    pub new_hash: String,
}

#[derive(Serialize)]
pub struct PlanReport {
    pub title: String,
    pub network: String,
    pub ledger: u32,
    pub atomic: bool,
    pub answer: Answer,
    pub upgrades: Vec<Part>,
    /// What breaks after each step but the last, in the given order.
    pub stages: Vec<Stage>,
    /// An order that breaks nothing, if one was found.
    pub order: Option<Vec<String>>,
    /// False when the search for an order stopped early.
    pub searched_all: bool,
    /// Every call with all upgrades in place.
    pub findings: Vec<Finding>,
}

impl PlanReport {
    pub fn failed(&self) -> bool {
        self.answer == Answer::Breaks || (!self.atomic && matches!(self.answer, Answer::OtherOrder | Answer::OneTransaction))
    }

    pub fn exit_code(&self) -> i32 {
        if self.answer == Answer::Nothing {
            2
        } else {
            self.failed() as i32
        }
    }

    pub fn verdict(&self) -> &'static str {
        match self.answer {
            Answer::Breaks => "Calls break even when everything is upgraded",
            Answer::AnyStep => "No break found, step by step in this order",
            Answer::OtherOrder => "This order breaks calls on the way, another one does not",
            Answer::OneTransaction => "Upgrade them in one transaction",
            Answer::Nothing => "Nothing could be compared",
        }
    }

    pub fn json(&self) -> serde_json::Value {
        let mut v = serde_json::to_value(self).unwrap();
        v["summary"] = serde_json::json!({ "verdict": self.verdict(), "failed": self.failed() });
        let why = |out: &mut serde_json::Value, f: &[Finding]| {
            for (f, o) in f.iter().zip(out.as_array_mut().unwrap()) {
                o["why"] = f.cause.as_ref().map(|c| c.text()).into();
                o["bad"] = f.bad().into();
            }
        };
        why(&mut v["findings"], &self.findings);
        for (i, s) in self.stages.iter().enumerate() {
            why(&mut v["stages"][i]["broken"], &s.broken);
        }
        v
    }

    pub fn text(&self) -> String {
        let mut s = format!("{}\n{} upgrades, {} calls, {} at ledger {}\n", self.verdict(), self.upgrades.len(), self.findings.len(), self.network, self.ledger);
        if self.atomic {
            s += "\n  In one transaction nobody can call a contract between two steps. One at a time, this would happen:\n";
        }
        for (i, g) in self.stages.iter().enumerate() {
            s += &format!(
                "\n  After step {} ({}): {}\n",
                i + 1,
                g.contract,
                if g.broken.is_empty() { "nothing breaks".into() } else { format!("{} call{}", g.broken.len(), if g.broken.len() == 1 { " breaks" } else { "s break" }) }
            );
            for f in g.broken.iter().take(6) {
                s += &format!("    {}.{}: {}\n", f.contract, f.function, f.cause.as_ref().map(|c| c.text()).unwrap_or_default());
            }
        }
        let bad: Vec<_> = self.findings.iter().filter(|f| f.bad()).collect();
        s += &format!(
            "\n  With all upgrades in place: {}\n",
            if bad.is_empty() { "nothing breaks".into() } else { format!("{} calls break, lose data or come out wrong", bad.len()) }
        );
        for f in bad {
            s += &format!("    {}.{}: {}\n", f.contract, f.function, f.cause.as_ref().map(|c| c.text()).unwrap_or_default());
        }
        if let (Answer::OtherOrder, Some(o)) = (self.answer, &self.order) {
            s += &format!("\n  This order works:\n{}", o.iter().map(|c| format!("    {c}\n")).collect::<String>());
        }
        if self.answer == Answer::OneTransaction && !self.searched_all {
            s += "\n  Not every order was tried.\n";
        }
        s + "\n  Only the calls Prova could find were run. It does not say the plan is safe.\n"
    }
}

/// How many different in-between states the search for an order may look at.
const BUDGET: usize = 60;

pub fn rehearse_plan(fork: &Rc<Fork>, o: &PlanOptions, say: &dyn Fn(&str), step: &dyn Fn(usize, usize, &Finding)) -> Result<PlanReport, String> {
    let n = o.upgrades.len();
    if n == 0 || n > 30 {
        return Err("a plan has between 1 and 30 upgrades".into());
    }
    say("Reading the code that runs now");
    let ids = o.upgrades.iter().map(|u| address(&u.id)).collect::<Result<Vec<_>, _>>()?;
    if ids.iter().collect::<BTreeSet<_>>().len() != n {
        return Err("the same contract is upgraded twice".into());
    }
    let dependents = o.dependent.iter().map(|d| address(d)).collect::<Result<Vec<_>, _>>()?;
    fork.prefetch_code(&ids.iter().chain(&dependents).cloned().collect::<Vec<_>>())?;
    let mut old = vec![];
    for (u, id) in o.upgrades.iter().zip(&ids) {
        if !u.new.starts_with(b"\0asm") {
            return Err(format!("the new code of {} is not a WASM file", u.id));
        }
        old.push(match &u.old {
            Some(w) => w.clone(),
            None => fork.live_wasm(id)?.ok_or(format!("{} is a built-in asset contract, it has no code to upgrade", u.id))?,
        });
    }
    let state =
        |on: &dyn Fn(usize) -> bool| -> Rc<Overrides> { Rc::new((0..n).map(|i| (ids[i].clone(), if on(i) { o.upgrades[i].new.clone() } else { old[i].clone() })).collect()) };

    let mut plan: Vec<(Call, String)> = vec![];
    for (i, id) in ids.iter().enumerate() {
        let kept: BTreeSet<String> = calls::functions(&o.upgrades[i].new).iter().map(|f| f.name.to_string()).collect();
        let probes = calls::argument_free(id, &old[i]).into_iter().filter(|c| kept.contains(&c.function));
        plan.extend(probes.map(|c| (c, "argument-free function".to_string())));
        if o.replay > 0 {
            say("Reading recent transactions");
            let found = calls::recent(fork, id, o.ledgers, o.replay)?;
            plan.extend(found.replays.into_iter().map(|r| (r.call, format!("transaction {}", r.tx))));
        }
    }
    for d in &dependents {
        if let (false, Some(w)) = (ids.contains(d), fork.live_wasm(d)?) {
            plan.extend(calls::argument_free(d, &w).into_iter().map(|c| (c, "dependent contract".into())));
        }
    }
    let mut once = HashSet::new();
    plan.retain(|(c, _)| once.insert(c.clone()));

    let types: Vec<(ScAddress, Types, Types)> = (0..n).map(|i| (ids[i].clone(), Types::read(&old[i]), Types::read(&o.upgrades[i].new))).collect();
    let before = state(&|_| false);
    let mut findings = vec![];
    // Which upgrades a call can notice: the contracts it touched, on either side.
    let mut touched: Vec<BTreeSet<usize>> = vec![];
    let (end, setup) = match &o.steps {
        Some(s) => (before.clone(), s),
        None => (state(&|_| true), &o.then),
    };
    for (call, source) in &plan {
        let (f, reads, _) = compare(fork, &before, &end, setup, call.clone(), source.clone(), &types)?;
        touched.push(reads.iter().filter_map(|k| if let LedgerKey::ContractData(d) = k { ids.iter().position(|i| *i == d.contract) } else { None }).collect());
        step(findings.len() + 1, plan.len(), &f);
        findings.push(f);
    }

    let mut seen: HashMap<Vec<usize>, Finding> = HashMap::new();
    let mut breaks = |done: &BTreeSet<usize>, first_only: bool| -> Result<Vec<Finding>, String> {
        let after = state(&|i| done.contains(&i));
        let mut out = vec![];
        for (k, (call, source)) in plan.iter().enumerate() {
            let here: Vec<usize> = touched[k].intersection(done).copied().collect();
            // Nothing this call touches has changed yet, or everything has.
            if here.is_empty() || findings[k].status == Status::Inconclusive || (here.len() == touched[k].len() && setup.is_empty()) {
                continue;
            }
            let mut id = here.clone();
            id.push(n + k);
            let f = match seen.get(&id) {
                Some(f) => f.clone(),
                None => {
                    let f = compare(fork, &before, &after, &[], call.clone(), source.clone(), &types)?.0;
                    seen.insert(id, f.clone());
                    f
                }
            };
            if f.bad() {
                out.push(f);
                if first_only {
                    break;
                }
            }
        }
        Ok(out)
    };

    let mut stages = vec![];
    for i in 1..n {
        say(&format!("Trying the state after step {i} of {n}"));
        stages.push(Stage { contract: o.upgrades[i - 1].id.clone(), broken: breaks(&(0..i).collect(), false)? });
    }
    let name = |v: &[usize]| v.iter().map(|i| o.upgrades[*i].id.clone()).collect::<Vec<_>>();
    let together_ok = !findings.iter().any(|f| f.bad());
    let (mut order, mut searched_all) = (None, true);
    let answer = if findings.iter().all(|f| f.status == Status::Inconclusive) {
        Answer::Nothing
    } else if !together_ok {
        Answer::Breaks
    } else if stages.iter().all(|s| s.broken.is_empty()) {
        order = Some(name(&(0..n).collect::<Vec<_>>()));
        Answer::AnyStep
    } else {
        say("Looking for an order that breaks nothing");
        let mut states: BTreeMap<BTreeSet<usize>, bool> = BTreeMap::new();
        let mut stack = vec![vec![]];
        while let Some(path) = stack.pop() {
            if path.len() == n {
                order = Some(name(&path));
                break;
            }
            for i in (0..n).rev().filter(|i| !path.contains(i)) {
                let mut next = path.clone();
                next.push(i);
                let set: BTreeSet<usize> = next.iter().copied().collect();
                if states.contains_key(&set) {
                    continue;
                }
                if states.len() >= BUDGET {
                    searched_all = false;
                    break;
                }
                let ok = set.len() == n || breaks(&set, true)?.is_empty();
                states.insert(set, ok);
                if ok {
                    stack.push(next);
                }
            }
        }
        if order.is_some() {
            Answer::OtherOrder
        } else {
            Answer::OneTransaction
        }
    };
    let sha = |w: &[u8]| hex::encode(Sha256::digest(w));
    Ok(PlanReport {
        title: o.title.clone(),
        network: o.network.clone(),
        ledger: fork.ledger.sequence_number,
        atomic: o.atomic,
        answer,
        upgrades: (0..n).map(|i| Part { contract: o.upgrades[i].id.clone(), old_hash: sha(&old[i]), new_hash: sha(&o.upgrades[i].new) }).collect(),
        stages,
        order,
        searched_all,
        findings,
    })
}
