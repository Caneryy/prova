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

#[test]
fn refuses_a_proposal_about_code_that_no_longer_runs() {
    let w = world();
    let mut s = w.step(&w.pool, POOL2);
    s.before = s.after.clone();
    assert_eq!(w.gate.try_propose(&w.a, &vec![&w.env, s], &BytesN::from_array(&w.env, &[0; 32]), &String::from_str(&w.env, "")), Err(Ok(Error::CodeMoved)));
    assert_eq!(w.gate.count(), 0);
}

/// Contracts that a step could call, and that try something the reviewers did not approve.
mod tricks {
    use super::super::*;
    #[contract]
    pub struct Again;
    #[contractimpl]
    impl Again {
        pub fn go(env: Env, gate: Address, id: u32) {
            super::GateClient::new(&env, &gate).apply(&id);
        }
    }
    #[contract]
    pub struct Smuggler;
    #[contractimpl]
    impl Smuggler {
        pub fn go(env: Env, pool: Address, wasm: BytesN<32>) {
            super::pool::Client::new(&env, &pool).upgrade(&wasm);
        }
    }
}

fn make_gate(reviewers: u32, twice: bool, approvals: u32, delay: u64, window: u64) -> bool {
    let env = Env::default();
    let mut list = Vec::new(&env);
    for _ in 0..reviewers {
        list.push_back(Address::generate(&env));
    }
    if twice {
        list.push_back(list.get(0).unwrap());
    }
    let rules = Rules { reviewers: list, approvals, delay, window };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| env.register(Gate, (rules,)))).is_ok()
}

#[test]
fn rules_that_protect_nothing_are_refused() {
    assert!(make_gate(20, false, 20, 0, 1));
    assert!(!make_gate(2, false, 0, 100, 1000), "no approvals");
    assert!(!make_gate(2, false, 3, 100, 1000), "more approvals than reviewers");
    assert!(!make_gate(1, true, 2, 100, 1000), "one reviewer counted twice");
    assert!(!make_gate(21, false, 2, 100, 1000), "too many reviewers");
    assert!(!make_gate(2, false, 2, 100, 0), "no time to apply");
    assert!(!make_gate(2, false, 2, u64::MAX, 1), "a time that wraps around");
}

#[test]
fn applies_in_the_first_and_the_last_second_and_not_after() {
    for (wait, result) in [(99, Err(Ok(Error::TooEarly))), (100, Ok(Ok(()))), (1100, Ok(Ok(()))), (1101, Err(Ok(Error::Expired)))] {
        let w = world();
        let id = w.propose(w.both());
        w.gate.approve(&w.b, &id);
        w.pass(wait);
        assert_eq!(w.gate.try_apply(&id), result, "after {wait} seconds");
    }
}

#[test]
fn every_decision_needs_the_signature_of_its_reviewer() {
    let w = world();
    let (id, steps, before) = (w.propose(w.both()), w.both(), code(&w.pool));
    w.env.set_auths(&[]);
    assert!(w.gate.try_propose(&w.a, &steps, &BytesN::from_array(&w.env, &[0; 32]), &String::from_str(&w.env, "")).is_err());
    assert!(w.gate.try_approve(&w.b, &id).is_err());
    assert!(w.gate.try_cancel(&w.b, &id).is_err());
    assert_eq!(w.gate.proposal(&id).approvals.len(), 1);
    assert_eq!(code(&w.pool), before);
}

#[test]
fn anyone_may_apply_what_was_approved() {
    let w = world();
    let id = w.propose(w.both());
    w.gate.approve(&w.b, &id);
    w.pass(100);
    w.env.set_auths(&[]);
    w.gate.apply(&id);
    assert_eq!(w.supply(), Some(4_200_000));
}

#[test]
fn a_closed_or_unknown_proposal_stays_closed() {
    let w = world();
    let id = w.propose(w.both());
    w.gate.approve(&w.b, &id);
    w.gate.cancel(&w.a, &id);
    w.pass(100);
    assert_eq!(w.gate.try_apply(&id), Err(Ok(Error::NotOpen)));
    assert_eq!(w.gate.try_cancel(&w.a, &id), Err(Ok(Error::NotOpen)));
    assert_eq!(w.gate.try_apply(&(id + 1)), Err(Ok(Error::NoSuchProposal)));
}

#[test]
fn a_step_cannot_apply_the_proposal_again() {
    let w = world();
    let again = w.env.register(tricks::Again, ());
    let mut steps = w.both();
    steps.push_back(Step { contract: again, function: Symbol::new(&w.env, "go"), args: vec![&w.env, w.gate.address.to_val(), 1u32.into_val(&w.env)], before: None, after: None });
    let (id, before) = (w.propose(steps), code(&w.pool));
    assert_eq!(id, 1);
    w.gate.approve(&w.b, &id);
    w.pass(100);
    assert!(w.gate.try_apply(&id).is_err());
    assert_eq!(code(&w.pool), before);
}

#[test]
fn a_called_contract_cannot_upgrade_in_the_name_of_the_gate() {
    let w = world();
    let smuggler = w.env.register(tricks::Smuggler, ());
    let h = w.env.deployer().upload_contract_wasm(POOL2);
    let step = Step { contract: smuggler, function: Symbol::new(&w.env, "go"), args: vec![&w.env, w.pool.to_val(), h.into_val(&w.env)], before: None, after: None };
    let (id, before) = (w.propose(vec![&w.env, step]), code(&w.pool));
    w.gate.approve(&w.b, &id);
    w.pass(100);
    w.env.set_auths(&[]);
    assert!(w.gate.try_apply(&id).is_err());
    assert_eq!(code(&w.pool), before);
}

/// 60 runs of 25 random actions. A second, simpler model of the rules decides what each `apply` must do.
#[test]
fn in_any_order_code_moves_only_when_every_rule_holds() {
    let mut seed = 20_261_220u64;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let (mut applied, mut refused) = (0, 0);
    for _ in 0..60 {
        let w = world();
        let start = code(&w.pool);
        let (mut now, mut moved) = (0u64, false);
        // For each proposal: when it was made, who approved, whether it is open.
        let mut model: std::vec::Vec<(u64, [bool; 2], bool)> = std::vec![];
        for _ in 0..25 {
            let pick = if model.is_empty() { 0 } else { next(model.len() as u64) as usize };
            match next(6) {
                0 if !moved => {
                    w.propose(w.both());
                    model.push((now, [true, false], true));
                }
                1 | 2 if !model.is_empty() => {
                    let who = next(2) as usize;
                    let m = &mut model[pick];
                    let ok = w.gate.try_approve([&w.a, &w.b][who], &(pick as u32 + 1)).is_ok();
                    assert_eq!(ok, m.2 && !m.1[who]);
                    m.1[who] |= ok;
                }
                3 => {
                    let s = next(300);
                    now += s;
                    w.pass(s);
                }
                4 if next(4) == 0 && !model.is_empty() => {
                    assert_eq!(w.gate.try_cancel(&w.b, &(pick as u32 + 1)).is_ok(), model[pick].2);
                    model[pick].2 = false;
                }
                _ if !model.is_empty() => {
                    let m = &mut model[pick];
                    let allowed = m.2 && m.1 == [true, true] && now >= m.0 + 100 && now <= m.0 + 1100 && !moved;
                    assert_eq!(w.gate.try_apply(&(pick as u32 + 1)).is_ok(), allowed);
                    if allowed {
                        (m.2, moved) = (false, true);
                        applied += 1;
                    } else {
                        refused += 1;
                    }
                }
                _ => {}
            }
            assert_eq!(code(&w.pool) != start, moved);
            assert_eq!(w.supply(), Some(4_200_000));
        }
    }
    assert!(applied > 10 && refused > 100, "the runs reached too little: {applied} applied, {refused} refused");
}
