#![no_std]
//! The token that goes with pool-v2. It needs `supply_index`, so it does not work with pool-v1 either.
use soroban_sdk::{contract, contractclient, contractimpl, contracttype, Address, BytesN, Env};

#[contractclient(name = "PoolClient")]
pub trait Pool {
    fn supplied(env: Env) -> i128;
    fn supply_index(env: Env) -> i128;
}

#[contracttype]
enum Key {
    Admin,
    Pool,
}

#[contract]
pub struct Token;

#[contractimpl]
impl Token {
    pub fn __constructor(env: Env, admin: Address, pool: Address) {
        env.storage().instance().set(&Key::Admin, &admin);
        env.storage().instance().set(&Key::Pool, &pool);
    }

    pub fn total_supply(env: Env) -> i128 {
        let pool = PoolClient::new(&env, &Self::pool(env.clone()));
        pool.supplied() * pool.supply_index() / 1_000_000
    }

    pub fn pool(env: Env) -> Address {
        env.storage().instance().get(&Key::Pool).unwrap()
    }

    pub fn upgrade(env: Env, wasm: BytesN<32>) {
        let admin: Address = env.storage().instance().get(&Key::Admin).unwrap();
        admin.require_auth();
        env.deployer().update_current_contract_wasm(wasm);
    }
}
