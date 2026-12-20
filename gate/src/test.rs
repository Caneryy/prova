extern crate std;
use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    vec, IntoVal,
};

mod pool {
    soroban_sdk::contractimport!(file = "../fixtures/pool_v1.wasm");
}
mod token {
    soroban_sdk::contractimport!(file = "../fixtures/token_v1.wasm");
}
const POOL2: &[u8] = include_bytes!("../../fixtures/pool_v2.wasm");
const TOKEN2: &[u8] = include_bytes!("../../fixtures/token_v2.wasm");

struct World {
    env: Env,
    gate: GateClient<'static>,
    a: Address,
    b: Address,
    pool: Address,
    token: Address,
}

fn world() -> World {
    let env = Env::default();
    env.mock_all_auths();
    let (a, b) = (Address::generate(&env), Address::generate(&env));
    let rules = Rules { reviewers: vec![&env, a.clone(), b.clone()], approvals: 2, delay: 100, window: 1000 };
    let id = env.register(Gate, (rules,));
    let pool = env.register(pool::WASM, (&id,));
    let token = env.register(token::WASM, (&id, &pool));
    World { gate: GateClient::new(&env, &id), env, a, b, pool, token }
}

impl World {
    fn step(&self, c: &Address, wasm: &[u8]) -> Step {
        let h = self.env.deployer().upload_contract_wasm(wasm);
        Step { contract: c.clone(), function: Symbol::new(&self.env, "upgrade"), args: vec![&self.env, h.into_val(&self.env)], before: code(c), after: Some(h) }
    }
    fn both(&self) -> Vec<Step> {
        vec![&self.env, self.step(&self.pool, POOL2), self.step(&self.token, TOKEN2)]
    }
    fn propose(&self, steps: Vec<Step>) -> u32 {
        self.gate.propose(&self.a, &steps, &BytesN::from_array(&self.env, &[1; 32]), &String::from_str(&self.env, ""))
    }
    fn pass(&self, s: u64) {
        self.env.ledger().with_mut(|l| l.timestamp += s);
    }
    fn supply(&self) -> Option<i128> {
        token::Client::new(&self.env, &self.token).try_total_supply().ok().and_then(|r| r.ok())
    }
}

#[test]
fn applies_both_upgrades_at_once() {
    let w = world();
    assert_eq!(w.supply(), Some(4_200_000));
    let steps = w.both();
    let id = w.propose(steps.clone());
    w.gate.approve(&w.b, &id);
    w.pass(100);
    w.gate.apply(&id);
    assert_eq!(w.supply(), Some(4_200_000));
    assert_eq!(code(&w.pool), steps.get(0).unwrap().after);
    assert_eq!(code(&w.token), steps.get(1).unwrap().after);
    assert_eq!(w.gate.try_apply(&id), Err(Ok(Error::NotOpen)));
}

#[test]
fn one_without_the_other_breaks_the_token() {
    let w = world();
    let id = w.propose(vec![&w.env, w.step(&w.pool, POOL2)]);
    w.gate.approve(&w.b, &id);
    w.pass(100);
    w.gate.apply(&id);
    assert_eq!(w.supply(), None);
}

#[test]
fn refuses_early_late_and_thin_approval() {
    let w = world();
    let id = w.propose(w.both());
    w.pass(100);
    assert_eq!(w.gate.try_apply(&id), Err(Ok(Error::NeedsApprovals)));
    assert_eq!(w.gate.try_approve(&w.a, &id), Err(Ok(Error::AlreadyApproved)));
    let id = w.propose(w.both());
    w.gate.approve(&w.b, &id);
    w.pass(99);
    assert_eq!(w.gate.try_apply(&id), Err(Ok(Error::TooEarly)));
    w.pass(1002);
    assert_eq!(w.gate.try_apply(&id), Err(Ok(Error::Expired)));
}

#[test]
fn refuses_when_the_code_moved_since_the_rehearsal() {
    let w = world();
    let (one, two) = (w.propose(vec![&w.env, w.step(&w.pool, POOL2)]), w.propose(w.both()));
    w.gate.approve(&w.b, &one);
    w.gate.approve(&w.b, &two);
    w.pass(100);
    w.gate.apply(&one);
    assert_eq!(w.gate.try_apply(&two), Err(Ok(Error::CodeMoved)));
    assert!(w.gate.proposal(&two).state == State::Open);
}

#[test]
fn a_failing_step_undoes_the_others() {
    let w = world();
    let before = code(&w.pool);
    let mut steps = w.both();
    steps.push_back(Step { contract: w.token.clone(), function: Symbol::new(&w.env, "nothing_here"), args: vec![&w.env], before: None, after: None });
    let id = w.propose(steps);
    w.gate.approve(&w.b, &id);
    w.pass(100);
    assert!(w.gate.try_apply(&id).is_err());
    assert_eq!(code(&w.pool), before);
    assert_eq!(w.supply(), Some(4_200_000));
}

#[test]
fn refuses_a_step_that_brings_other_code_than_approved() {
    let w = world();
    let mut s = w.step(&w.pool, POOL2);
    s.args = vec![&w.env, w.env.deployer().upload_contract_wasm(TOKEN2).into_val(&w.env)];
    let id = w.propose(vec![&w.env, s]);
    w.gate.approve(&w.b, &id);
    w.pass(100);
    assert_eq!(w.gate.try_apply(&id), Err(Ok(Error::WrongCode)));
    assert_eq!(w.supply(), Some(4_200_000));
}

#[test]
fn refuses_an_upgrade_that_was_not_declared() {
    let w = world();
    let mut s = w.step(&w.pool, POOL2);
    (s.before, s.after) = (None, None);
    let id = w.propose(vec![&w.env, s]);
    w.gate.approve(&w.b, &id);
    w.pass(100);
    assert_eq!(w.gate.try_apply(&id), Err(Ok(Error::WrongCode)));
}

#[test]
fn strangers_cannot_propose_and_one_reviewer_can_stop() {
    let w = world();
    let x = Address::generate(&w.env);
    assert_eq!(w.gate.try_propose(&x, &w.both(), &BytesN::from_array(&w.env, &[0; 32]), &String::from_str(&w.env, "")), Err(Ok(Error::NotReviewer)));
    let id = w.propose(w.both());
    assert_eq!(w.gate.try_cancel(&x, &id), Err(Ok(Error::NotReviewer)));
    w.gate.cancel(&w.b, &id);
    assert_eq!(w.gate.try_approve(&w.b, &id), Err(Ok(Error::NotOpen)));
}

#[test]
fn rejects_unclear_steps() {
    let w = world();
    let mut s = w.step(&w.pool, POOL2);
    s.after = None;
    let no = |steps: Vec<Step>| w.gate.try_propose(&w.a, &steps, &BytesN::from_array(&w.env, &[0; 32]), &String::from_str(&w.env, ""));
    assert_eq!(no(vec![&w.env, s]), Err(Ok(Error::BadSteps)));
    assert_eq!(no(vec![&w.env]), Err(Ok(Error::BadSteps)));
    let mut s = w.step(&w.pool, POOL2);
    s.contract = w.gate.address.clone();
    assert_eq!(no(vec![&w.env, s]), Err(Ok(Error::BadSteps)));
}

#[test]
fn only_the_gate_can_upgrade() {
    let w = world();
    let h = w.env.deployer().upload_contract_wasm(POOL2);
    w.env.set_auths(&[]);
    assert!(pool::Client::new(&w.env, &w.pool).try_upgrade(&h).is_err());
}
