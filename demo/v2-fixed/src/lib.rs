#![no_std]
//! Adds the same tier under a new key and converts v1 savers when they are first read.
use soroban_sdk::{contract, contractevent, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
#[derive(Clone)]
pub enum Key {
    Admin,
    Total,
    Saver(Address),
    SaverV2(Address),
}

#[contracttype]
#[derive(Clone)]
pub struct Saver {
    pub balance: i128,
    pub since: u64,
    pub tier: u32,
}

/// The shape v1 stored.
#[contracttype]
#[derive(Clone)]
pub struct SaverV1 {
    pub balance: i128,
    pub since: u64,
}

#[contractevent]
pub struct Saved {
    #[topic]
    pub who: Address,
    pub balance: i128,
}

#[contract]
pub struct Savings;

#[contractimpl]
impl Savings {
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&Key::Admin, &admin);
        env.storage().instance().set(&Key::Total, &0i128);
    }

    /// Records savings. A demo ledger: no tokens move.
    pub fn save(env: Env, who: Address, amount: i128) -> i128 {
        who.require_auth();
        assert!(amount > 0, "amount must be positive");
        let mut s = load(&env, &who);
        s.balance += amount;
        env.storage().persistent().set(&Key::SaverV2(who.clone()), &s);
        env.storage().instance().set(&Key::Total, &(Self::total(env.clone()) + amount));
        Saved { who, balance: s.balance }.publish(&env);
        s.balance
    }

    pub fn balance(env: Env, who: Address) -> i128 {
        load(&env, &who).balance
    }

    pub fn total(env: Env) -> i128 {
        env.storage().instance().get(&Key::Total).unwrap()
    }

    pub fn tier(env: Env, who: Address) -> u32 {
        load(&env, &who).tier
    }

    pub fn upgrade(env: Env, wasm: BytesN<32>) {
        let admin: Address = env.storage().instance().get(&Key::Admin).unwrap();
        admin.require_auth();
        env.deployer().update_current_contract_wasm(wasm);
    }
}

fn load(env: &Env, who: &Address) -> Saver {
    let store = env.storage().persistent();
    if let Some(s) = store.get(&Key::SaverV2(who.clone())) {
        return s;
    }
    let old: Option<SaverV1> = store.get(&Key::Saver(who.clone()));
    match old {
        Some(o) => Saver { balance: o.balance, since: o.since, tier: 0 },
        None => Saver { balance: 0, since: env.ledger().timestamp(), tier: 0 },
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn saves_and_reads_back() {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let id = env.register(Savings, (admin,));
        let c = SavingsClient::new(&env, &id);
        let ana = Address::generate(&env);
        assert_eq!(c.save(&ana, &40), 40);
        assert_eq!(c.save(&ana, &2), 42);
        assert_eq!(c.balance(&ana), 42);
        assert_eq!(c.total(), 42);
        assert_eq!(c.tier(&ana), 0);
    }
}
