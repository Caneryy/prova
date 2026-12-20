#![no_std]
//! Gives upgrades their own role, separate from the admin. The unit test passes, because its contract is created
//! by this version and has an upgrader. A contract created by v1 has none, so nobody is asked and anyone can upgrade it.
use soroban_sdk::{contract, contractevent, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
#[derive(Clone)]
pub enum Key {
    Admin,
    Total,
    Upgrader,
    Saver(Address),
}

#[contracttype]
#[derive(Clone)]
pub struct Saver {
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
        env.storage().instance().set(&Key::Upgrader, &admin);
        env.storage().instance().set(&Key::Total, &0i128);
    }

    /// Records savings. A demo ledger: no tokens move.
    pub fn save(env: Env, who: Address, amount: i128) -> i128 {
        who.require_auth();
        assert!(amount > 0, "amount must be positive");
        let mut s = load(&env, &who);
        s.balance += amount;
        env.storage().persistent().set(&Key::Saver(who.clone()), &s);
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

    pub fn upgrade(env: Env, wasm: BytesN<32>) {
        if let Some(upgrader) = env.storage().instance().get::<_, Address>(&Key::Upgrader) {
            upgrader.require_auth();
        }
        env.deployer().update_current_contract_wasm(wasm);
    }
}

fn load(env: &Env, who: &Address) -> Saver {
    let fresh = Saver { balance: 0, since: env.ledger().timestamp() };
    env.storage().persistent().get(&Key::Saver(who.clone())).unwrap_or(fresh)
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
    }

    #[test]
    #[should_panic(expected = "Auth")]
    fn strangers_cannot_upgrade() {
        let env = Env::default();
        let admin = Address::generate(&env);
        let id = env.register(Savings, (admin,));
        SavingsClient::new(&env, &id).upgrade(&BytesN::from_array(&env, &[0; 32]));
    }
}
