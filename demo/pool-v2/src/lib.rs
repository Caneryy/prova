#![no_std]
//! The pool after a tidy-up: `index` is now called `supply_index`. Nothing inside the pool notices.
use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env};

#[contracttype]
enum Key {
    Admin,
    Supplied,
    Index,
}

#[contract]
pub struct Pool;

#[contractimpl]
impl Pool {
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&Key::Admin, &admin);
        env.storage().instance().set(&Key::Supplied, &4_000_000i128);
        env.storage().instance().set(&Key::Index, &1_050_000i128);
    }

    pub fn supplied(env: Env) -> i128 {
        env.storage().instance().get(&Key::Supplied).unwrap()
    }

    /// How much one unit of supply has grown to, in millionths.
    pub fn supply_index(env: Env) -> i128 {
        env.storage().instance().get(&Key::Index).unwrap()
    }

    pub fn upgrade(env: Env, wasm: BytesN<32>) {
        let admin: Address = env.storage().instance().get(&Key::Admin).unwrap();
        admin.require_auth();
        env.deployer().update_current_contract_wasm(wasm);
    }
}
