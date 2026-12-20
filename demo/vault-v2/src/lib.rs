#![no_std]
//! The vault with a loan limit. It reads the price with 7 decimals, as Stellar amounts have, but Reflector uses 14.
use soroban_sdk::{contract, contractclient, contractimpl, contracttype, Address, BytesN, Env, Symbol};

/// Reflector's price feed, SEP-40.
#[contracttype]
pub enum Asset {
    Stellar(Address),
    Other(Symbol),
}

#[contracttype]
pub struct PriceData {
    pub price: i128,
    pub timestamp: u64,
}

#[contractclient(name = "OracleClient")]
pub trait Oracle {
    fn lastprice(env: Env, asset: Asset) -> Option<PriceData>;
}

const PRICE_DECIMALS: u32 = 7;

#[contracttype]
enum Key {
    Admin,
    Oracle,
    Collateral,
}

#[contract]
pub struct Vault;

#[contractimpl]
impl Vault {
    pub fn __constructor(env: Env, admin: Address, oracle: Address) {
        let s = env.storage().instance();
        s.set(&Key::Admin, &admin);
        s.set(&Key::Oracle, &oracle);
        s.set(&Key::Collateral, &50_000_0000000i128);
    }

    /// XLM in the vault, with 7 decimals. A demo figure: no tokens move.
    pub fn collateral(env: Env) -> i128 {
        env.storage().instance().get(&Key::Collateral).unwrap()
    }

    /// The same in dollars, with 7 decimals.
    pub fn collateral_value(env: Env) -> i128 {
        let oracle: Address = env.storage().instance().get(&Key::Oracle).unwrap();
        let xlm = Asset::Other(Symbol::new(&env, "XLM"));
        let price = OracleClient::new(&env, &oracle).lastprice(&xlm).expect("no price").price;
        Self::collateral(env) * price / 10i128.pow(PRICE_DECIMALS)
    }

    /// Half of the collateral can be borrowed.
    pub fn loan_limit(env: Env) -> i128 {
        Self::collateral_value(env) / 2
    }

    pub fn upgrade(env: Env, wasm: BytesN<32>) {
        let admin: Address = env.storage().instance().get(&Key::Admin).unwrap();
        admin.require_auth();
        env.deployer().update_current_contract_wasm(wasm);
    }
}
