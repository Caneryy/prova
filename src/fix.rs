//! Suggests Rust for a stored entry the new code cannot read. A starting point for a person, never applied.
use crate::explain::Cause;
use soroban_env_host::xdr::*;

fn ty(t: &ScSpecTypeDef) -> String {
    use ScSpecTypeDef as T;
    match t {
        T::Bool => "bool".into(),
        T::U32 => "u32".into(),
        T::I32 => "i32".into(),
        T::U64 => "u64".into(),
        T::I64 => "i64".into(),
        T::U128 => "u128".into(),
        T::I128 => "i128".into(),
        T::Address | T::MuxedAddress => "Address".into(),
        T::Bytes => "Bytes".into(),
        T::String => "String".into(),
        T::Symbol => "Symbol".into(),
        T::BytesN(b) => format!("BytesN<{}>", b.n),
        T::Option(o) => format!("Option<{}>", ty(&o.value_type)),
        T::Vec(v) => format!("Vec<{}>", ty(&v.element_type)),
        T::Map(m) => format!("Map<{}, {}>", ty(&m.key_type), ty(&m.value_type)),
        T::Tuple(t) => format!("({},)", t.value_types.iter().map(ty).collect::<Vec<_>>().join(", ")),
        T::Udt(u) => u.name.to_string(),
        other => other.name().to_string(),
    }
}

fn fields(wasm: &[u8], name: &str) -> Vec<(String, String)> {
    soroban_spec::read::from_wasm(wasm)
        .unwrap_or_default()
        .iter()
        .find_map(|e| match e {
            ScSpecEntry::UdtStructV0(s) if s.name.to_string() == name => Some(s.fields.iter().map(|f| (f.name.to_string(), ty(&f.type_))).collect()),
            _ => None,
        })
        .unwrap_or_default()
}

pub fn suggest(old: &[u8], new: &[u8], cause: &Cause) -> Option<String> {
    match cause {
        Cause::StoredShape { type_name: t, missing, .. } => {
            let (was, is) = (fields(old, t), fields(new, t));
            if was.is_empty() || is.is_empty() {
                return None;
            }
            let list = |f: &[(String, String)]| f.iter().map(|(n, t)| format!("    pub {n}: {t},\n")).collect::<String>();
            let build: String = is
                .iter()
                .map(|(n, ty)| {
                    let before = was.iter().find(|(m, _)| m == n);
                    match before {
                        Some((_, b)) if b == ty => format!("            {n}: old.{n},\n"),
                        Some((_, b)) => format!("            {n}: todo!(\"turn the old {b} into {ty}\"),\n"),
                        None => format!("            {n}: todo!(\"choose a value for entries stored before this upgrade\"),\n"),
                    }
                })
                .collect();
            let _ = missing;
            Some(format!(
                "/// {t} as it is stored today.
#[contracttype]
#[derive(Clone)]
pub struct {t}V1 {{
{}}}

impl From<{t}V1> for {t} {{
    fn from(old: {t}V1) -> Self {{
        {t} {{
{build}        }}
    }}
}}

/// Write the new shape under a new key. An old entry is read in its old shape and converted.
/// Use this wherever {t} is loaded, and save only to `new_key`.
fn load_{}<K: IntoVal<Env, Val>>(env: &Env, new_key: &K, old_key: &K) -> Option<{t}> {{
    let s = env.storage().persistent();
    s.get(new_key).or_else(|| s.get::<K, {t}V1>(old_key).map(Into::into))
}}
",
                list(&was),
                t.to_lowercase()
            ))
        }
        Cause::LostEntry { key_type, case, .. } => Some(format!(
            "// Keep the case in {key_type}, so the old entries can still be found:
//     {case}(...),
// Then read the new key first and fall back to the old one.
fn load<V: TryFromVal<Env, Val>>(env: &Env, new_key: &{key_type}, old_key: &{key_type}) -> Option<V> {{
    let s = env.storage().persistent();
    s.get(new_key).or_else(|| s.get(old_key))
}}
"
        )),
        _ => None,
    }
}
