// Printed by `prova check` for savings_v2. The one edit: the todo!() for `tier` became 0.
use crate::Saver;
use soroban_sdk::{contracttype, Env, IntoVal, Val};

/// Saver as it is stored today.
#[contracttype]
#[derive(Clone)]
pub struct SaverV1 {
    pub balance: i128,
    pub since: u64,
}

impl From<SaverV1> for Saver {
    fn from(old: SaverV1) -> Self {
        Saver {
            balance: old.balance,
            since: old.since,
            tier: 0,
        }
    }
}

/// Write the new shape under a new key. An old entry is read in its old shape and converted.
/// Use this wherever Saver is loaded, and save only to `new_key`.
pub fn load_saver<K: IntoVal<Env, Val>>(env: &Env, new_key: &K, old_key: &K) -> Option<Saver> {
    let s = env.storage().persistent();
    s.get(new_key).or_else(|| s.get::<K, SaverV1>(old_key).map(Into::into))
}
