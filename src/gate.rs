//! Reads proposals from a Prova Gate by running its own read functions on the fork.
use crate::explain::show;
use crate::fork::{Call, Fork, Overrides};
use crate::rehearse::{address, uploaded};
use serde::Serialize;
use soroban_env_host::xdr::{ScAddress, ScVal};
use std::{collections::HashMap, rc::Rc};

#[derive(Serialize, Clone)]
pub struct GateStep {
    pub contract: String,
    pub function: String,
    pub args: Vec<String>,
    pub before: Option<String>,
    pub after: Option<String>,
    /// Code the contract runs at the moment of reading.
    pub live: Option<String>,
    #[serde(skip)]
    pub call: Call,
}

#[derive(Serialize, Clone)]
pub struct Proposal {
    pub id: u32,
    pub proposer: String,
    pub steps: Vec<GateStep>,
    pub report: String,
    pub link: String,
    pub approvals: Vec<String>,
    pub ready_at: u64,
    pub expires_at: u64,
    pub state: String,
}

#[derive(Serialize, Clone)]
pub struct Gate {
    pub id: String,
    pub reviewers: Vec<String>,
    pub approvals: u64,
    pub delay: u64,
    pub window: u64,
    pub count: u32,
}

type Fields = HashMap<String, ScVal>;

fn fields(v: &ScVal) -> Option<Fields> {
    let ScVal::Map(Some(m)) = v else { return None };
    Some(m.iter().map(|e| (show(&e.key), e.val.clone())).collect())
}

fn list(v: Option<&ScVal>) -> Vec<ScVal> {
    match v {
        Some(ScVal::Vec(Some(v))) => v.to_vec(),
        _ => vec![],
    }
}

fn number(v: Option<&ScVal>) -> u64 {
    match v {
        Some(ScVal::U64(n)) => *n,
        Some(ScVal::U32(n)) => *n as u64,
        _ => 0,
    }
}

fn hash(v: Option<&ScVal>) -> Option<String> {
    match v {
        Some(ScVal::Bytes(b)) => Some(hex::encode(b.as_slice())),
        _ => None,
    }
}

fn ask(fork: &Rc<Fork>, gate: &ScAddress, function: &str, args: Vec<ScVal>) -> Result<ScVal, String> {
    let call = Call { contract: gate.clone(), function: function.into(), args };
    fork.run(&Rc::new(Overrides::new()), &[call])?.result.map_err(|_| format!("{gate} did not answer {function}. Is it a Prova Gate?"))
}

pub fn gate(fork: &Rc<Fork>, id: &str) -> Result<Gate, String> {
    let a = address(id)?;
    let r = fields(&ask(fork, &a, "rules", vec![])?).ok_or("this is not a Prova Gate")?;
    Ok(Gate {
        id: id.into(),
        reviewers: list(r.get("reviewers")).iter().map(show).collect(),
        approvals: number(r.get("approvals")),
        delay: number(r.get("delay")),
        window: number(r.get("window")),
        count: number(Some(&ask(fork, &a, "count", vec![])?)) as u32,
    })
}

pub fn proposal(fork: &Rc<Fork>, gate: &str, id: u32) -> Result<Proposal, String> {
    let p = fields(&ask(fork, &address(gate)?, "proposal", vec![ScVal::U32(id)])?).ok_or("this is not a Prova Gate")?;
    let text = |v: Option<&ScVal>| match v {
        Some(ScVal::String(s)) => s.to_string(),
        Some(v) => show(v),
        None => String::new(),
    };
    let mut steps = vec![];
    for s in list(p.get("steps")) {
        let s = fields(&s).ok_or("a step could not be read")?;
        let Some(ScVal::Address(contract)) = s.get("contract") else { return Err("a step has no contract".into()) };
        let args = list(s.get("args"));
        let function = text(s.get("function"));
        steps.push(GateStep {
            contract: contract.to_string(),
            args: args.iter().map(show).collect(),
            before: hash(s.get("before")),
            after: hash(s.get("after")),
            live: fork.live_hash(contract)?,
            call: Call { contract: contract.clone(), function: function.clone(), args },
            function,
        });
    }
    Ok(Proposal {
        id,
        proposer: text(p.get("proposer")),
        steps,
        report: hash(p.get("report")).unwrap_or_default(),
        link: text(p.get("link")),
        approvals: list(p.get("approvals")).iter().map(show).collect(),
        ready_at: number(p.get("ready_at")),
        expires_at: number(p.get("expires_at")),
        state: text(p.get("state")).to_lowercase(),
    })
}

/// The plan a proposal stands for, and whether its own calls run on today's state.
pub fn plan(fork: &Rc<Fork>, p: &Proposal) -> Result<(crate::plan::PlanOptions, Result<(), String>), String> {
    let mut o = crate::plan::PlanOptions { atomic: true, title: format!("Proposal {}", p.id), ..Default::default() };
    for s in &p.steps {
        match (&s.before, &s.after) {
            (Some(b), Some(a)) => o.upgrades.push(crate::plan::Upgrade { id: s.contract.clone(), old: Some(uploaded(fork, b)?), new: uploaded(fork, a)? }),
            _ => o.then.push(s.call.clone()),
        }
    }
    let moved = p.steps.iter().any(|s| s.before.is_some() && s.before != s.live);
    let calls: Vec<Call> = p.steps.iter().map(|s| s.call.clone()).collect();
    let dry = if moved {
        Err("A contract no longer runs the code this proposal replaces.".into())
    } else {
        fork.run(&Rc::new(Overrides::new()), &calls)?.result.map(|_| ())
    };
    if dry.is_ok() {
        o.steps = Some(calls);
    }
    Ok((o, dry))
}
