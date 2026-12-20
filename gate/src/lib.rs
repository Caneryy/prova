#![no_std]
//! Prova Gate. Make it the admin of your contracts, and an upgrade can only happen this way:
//! someone proposes exact code, reviewers approve it, a delay passes, and every step is applied
//! in one transaction. Not audited.
use soroban_sdk::{contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, Address, BytesN, Env, Executable, String, Symbol, Val, Vec};

#[contracterror]
#[derive(Copy, Clone, Debug, PartialEq)]
#[repr(u32)]
pub enum Error {
    BadRules = 1,
    NotReviewer = 2,
    NoSuchProposal = 3,
    NotOpen = 4,
    AlreadyApproved = 5,
    NeedsApprovals = 6,
    TooEarly = 7,
    Expired = 8,
    /// The contract no longer runs the code that was rehearsed.
    CodeMoved = 9,
    /// The step ran, but the contract does not run the code that was approved.
    WrongCode = 10,
    BadSteps = 11,
}

/// One call the Gate makes. For an upgrade, `before` and `after` name the code it replaces and the code it brings.
#[contracttype]
#[derive(Clone)]
pub struct Step {
    pub contract: Address,
    pub function: Symbol,
    pub args: Vec<Val>,
    pub before: Option<BytesN<32>>,
    pub after: Option<BytesN<32>>,
}

#[contracttype]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Open,
    Applied,
    Cancelled,
}

#[contracttype]
#[derive(Clone)]
pub struct Proposal {
    pub proposer: Address,
    pub steps: Vec<Step>,
    /// SHA-256 of the report this proposal refers to. It names a report, it does not prove it right.
    pub report: BytesN<32>,
    pub link: String,
    pub approvals: Vec<Address>,
    pub ready_at: u64,
    pub expires_at: u64,
    pub state: State,
}

/// Fixed for good when the Gate is deployed, so nobody can shorten the delay for one upgrade.
#[contracttype]
#[derive(Clone)]
pub struct Rules {
    pub reviewers: Vec<Address>,
    pub approvals: u32,
    /// Seconds between proposing and applying.
    pub delay: u64,
    /// Seconds a proposal stays applicable after the delay. Old rehearsals stop counting.
    pub window: u64,
}

#[contracttype]
enum Key {
    Rules,
    Count,
    Proposal(u32),
}

#[contractevent]
pub struct Proposed {
    #[topic]
    pub id: u32,
    pub proposer: Address,
    pub ready_at: u64,
}

#[contractevent]
pub struct Approved {
    #[topic]
    pub id: u32,
    pub reviewer: Address,
}

#[contractevent]
pub struct Applied {
    #[topic]
    pub id: u32,
}

#[contractevent]
pub struct Cancelled {
    #[topic]
    pub id: u32,
    pub reviewer: Address,
}

const DAY: u32 = 17_280;

#[contract]
pub struct Gate;

#[contractimpl]
impl Gate {
    pub fn __constructor(env: Env, rules: Rules) {
        let n = rules.reviewers.len();
        for (i, r) in rules.reviewers.iter().enumerate() {
            if rules.reviewers.first_index_of(&r) != Some(i as u32) {
                panic_with_error!(&env, Error::BadRules);
            }
        }
        if rules.approvals == 0 || rules.approvals > n || n > 20 || rules.window == 0 || rules.delay.checked_add(rules.window).is_none() {
            panic_with_error!(&env, Error::BadRules);
        }
        env.storage().instance().set(&Key::Rules, &rules);
        env.storage().instance().set(&Key::Count, &0u32);
    }

    /// Opens a proposal. Only a reviewer can, and it counts as that reviewer's approval.
    pub fn propose(env: Env, proposer: Address, steps: Vec<Step>, report: BytesN<32>, link: String) -> Result<u32, Error> {
        let rules = reviewer(&env, &proposer)?;
        if steps.is_empty() || steps.len() > 20 || link.len() > 200 {
            return Err(Error::BadSteps);
        }
        for s in steps.iter() {
            // An upgrade has to say both what it replaces and what it brings. The Gate never calls itself.
            if s.before.is_some() != s.after.is_some() || s.contract == env.current_contract_address() {
                return Err(Error::BadSteps);
            }
            if let Some(b) = &s.before {
                if code(&s.contract).as_ref() != Some(b) {
                    return Err(Error::CodeMoved);
                }
            }
        }
        let id = Self::count(env.clone()) + 1;
        let ready_at = env.ledger().timestamp() + rules.delay;
        let p = Proposal {
            approvals: Vec::from_array(&env, [proposer.clone()]),
            proposer: proposer.clone(),
            steps,
            report,
            link,
            ready_at,
            expires_at: ready_at + rules.window,
            state: State::Open,
        };
        env.storage().instance().set(&Key::Count, &id);
        save(&env, id, &p);
        Proposed { id, proposer, ready_at }.publish(&env);
        Ok(id)
    }

    pub fn approve(env: Env, reviewer_: Address, id: u32) -> Result<(), Error> {
        reviewer(&env, &reviewer_)?;
        let mut p = open(&env, id)?;
        if p.approvals.contains(&reviewer_) {
            return Err(Error::AlreadyApproved);
        }
        p.approvals.push_back(reviewer_.clone());
        save(&env, id, &p);
        Approved { id, reviewer: reviewer_ }.publish(&env);
        Ok(())
    }

    /// Any single reviewer can stop a proposal.
    pub fn cancel(env: Env, reviewer_: Address, id: u32) -> Result<(), Error> {
        reviewer(&env, &reviewer_)?;
        let mut p = open(&env, id)?;
        p.state = State::Cancelled;
        save(&env, id, &p);
        Cancelled { id, reviewer: reviewer_ }.publish(&env);
        Ok(())
    }

    /// Runs every step, or none. Anyone can call it once the proposal is ready.
    pub fn apply(env: Env, id: u32) -> Result<(), Error> {
        let mut p = open(&env, id)?;
        let now = env.ledger().timestamp();
        if p.approvals.len() < Self::rules(env.clone()).approvals {
            return Err(Error::NeedsApprovals);
        }
        if now < p.ready_at {
            return Err(Error::TooEarly);
        }
        if now > p.expires_at {
            return Err(Error::Expired);
        }
        // Closed first, so a step cannot come back and apply it twice.
        p.state = State::Applied;
        save(&env, id, &p);
        // All of them, before anything moves.
        for s in p.steps.iter() {
            if s.before.is_some() && code(&s.contract) != s.before {
                return Err(Error::CodeMoved);
            }
        }
        for s in p.steps.iter() {
            let was = code(&s.contract);
            env.invoke_contract::<Val>(&s.contract, &s.function, s.args.clone());
            // A step that does not declare an upgrade must not turn out to be one.
            if code(&s.contract) != s.after.or(was) {
                return Err(Error::WrongCode);
            }
        }
        Applied { id }.publish(&env);
        Ok(())
    }

    pub fn proposal(env: Env, id: u32) -> Result<Proposal, Error> {
        env.storage().persistent().get(&Key::Proposal(id)).ok_or(Error::NoSuchProposal)
    }

    pub fn count(env: Env) -> u32 {
        env.storage().instance().get(&Key::Count).unwrap()
    }

    pub fn rules(env: Env) -> Rules {
        env.storage().instance().get(&Key::Rules).unwrap()
    }
}

fn reviewer(env: &Env, who: &Address) -> Result<Rules, Error> {
    who.require_auth();
    let rules = Gate::rules(env.clone());
    if rules.reviewers.contains(who) {
        Ok(rules)
    } else {
        Err(Error::NotReviewer)
    }
}

fn open(env: &Env, id: u32) -> Result<Proposal, Error> {
    let p = Gate::proposal(env.clone(), id)?;
    if p.state == State::Open {
        Ok(p)
    } else {
        Err(Error::NotOpen)
    }
}

fn save(env: &Env, id: u32, p: &Proposal) {
    let k = Key::Proposal(id);
    env.storage().persistent().set(&k, p);
    env.storage().persistent().extend_ttl(&k, 30 * DAY, 90 * DAY);
    env.storage().instance().extend_ttl(30 * DAY, 90 * DAY);
}

fn code(contract: &Address) -> Option<BytesN<32>> {
    match contract.executable() {
        Some(Executable::Wasm(h)) => Some(h),
        _ => None,
    }
}

#[cfg(test)]
mod test;
