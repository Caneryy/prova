use crate::explain::{Cause, TypeChange};
use serde::Serialize;

macro_rules! line {
    ($($t:tt)*) => { format!($($t)*) + "\n" };
}

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Broken,
    /// The call still works but answers differently, because the new code no longer finds an entry.
    Lost,
    /// The new code no longer asks for a signature the old code asked for.
    Opened,
    Changed,
    Same,
    Fixed,
    /// The call already fails on the current code, so it says nothing about the new code.
    Inconclusive,
}

impl Finding {
    /// Something a person has to look at before this ships.
    pub fn bad(&self) -> bool {
        matches!(self.status, Status::Broken | Status::Lost | Status::Opened)
            || matches!((self.status, &self.cause), (Status::Changed, Some(Cause::Scaled { .. } | Cause::Rule { .. })))
    }
}

#[derive(Serialize, Clone)]
pub struct Finding {
    pub contract: String,
    pub function: String,
    pub args: Vec<String>,
    pub source: String,
    pub status: Status,
    pub before: String,
    pub after: String,
    pub cause: Option<Cause>,
    /// Processor instructions on the old and the new code.
    pub cost: Option<(i64, i64)>,
}

#[derive(Serialize)]
pub struct Report {
    pub title: String,
    /// Any different answer counts as a failure.
    pub strict: bool,
    pub contract: String,
    pub network: String,
    pub ledger: u32,
    pub rehearsed_at: u64,
    pub old_hash: String,
    pub new_hash: String,
    pub assumed: Vec<String>,
    pub after_upgrade: Vec<String>,
    pub setup_error: Option<String>,
    pub type_changes: Vec<TypeChange>,
    pub removed_functions: Vec<String>,
    pub stale_entries: Vec<Cause>,
    pub functions_total: usize,
    pub untested: Vec<String>,
    pub dependents: Vec<String>,
    pub data_entries: usize,
    pub archived: usize,
    pub transactions_seen: usize,
    pub replayed: usize,
    pub replay_truncated: bool,
    /// Rust to start a fix from, one per kind of problem.
    pub fixes: Vec<String>,
    pub findings: Vec<Finding>,
    /// Functions that ask for a signature, and were compared for it.
    pub guarded: Vec<String>,
    /// The user's rules, and those of them that no call tested.
    pub rules: Vec<String>,
    pub untested_rules: Vec<String>,
}

fn short(s: &str) -> String {
    if s.len() == 56 && s.is_ascii() {
        format!("{}...{}", &s[..5], &s[52..])
    } else {
        s.into()
    }
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        s.chars().take(n).collect::<String>() + "..."
    } else {
        s.into()
    }
}

impl Cause {
    pub fn text(&self) -> String {
        match self {
            Cause::StoredShape { entry, type_name, missing, unexpected, .. } => {
                let mut why = vec![];
                if !missing.is_empty() {
                    why.push(format!("it has no {}", missing.join(", ")));
                }
                if !unexpected.is_empty() {
                    why.push(format!("it still has {}", unexpected.join(", ")));
                }
                format!("The stored entry {entry} was written as the old {type_name}: {}.", why.join(" and "))
            }
            Cause::LostEntry { entry, key_type, case, .. } => {
                format!("The new code never finds the stored entry {entry}: {key_type} no longer has {case}. The data is still on the ledger, but unused.")
            }
            Cause::RemovedCase { entry, type_name, case, .. } => format!("The stored entry {entry} uses {type_name}::{case}, which the new code no longer has."),
            Cause::MissingFunction { contract, function } => format!("{} no longer has the function {function}.", short(contract)),
            Cause::ContractError { message } => format!("The new code stopped with {message}."),
            Cause::Scaled { zeros, larger } => {
                format!("The answer has {zeros} {} zeros. The new code probably reads a number with the wrong decimals.", if *larger { "extra" } else { "fewer" })
            }
            Cause::Unguarded { was, anyone } => {
                let who = was.iter().map(|w| short(w)).collect::<Vec<_>>().join(" and ");
                format!("Today this needs the signature of {who}. The new code does not ask for it{}.", if *anyone { ", so anyone can call it" } else { "" })
            }
            Cause::Rule { rule } => format!("Your rule \"{rule}\" does not allow this answer to change that much."),
            Cause::Other { message } => format!("{message}."),
        }
    }
}

impl Report {
    pub fn count(&self, s: Status) -> usize {
        self.findings.iter().filter(|f| f.status == s).count()
    }

    fn fails(&self, f: &Finding) -> bool {
        f.bad() || (self.strict && f.status == Status::Changed)
    }

    pub fn failed(&self) -> bool {
        self.setup_error.is_some() || self.findings.iter().any(|f| self.fails(f))
    }

    pub fn exit_code(&self) -> i32 {
        match (self.failed(), self.empty()) {
            (true, _) => 1,
            (_, true) => 2,
            // A rule nobody tested must not read as a rule that held.
            _ if !self.untested_rules.is_empty() => 2,
            _ => 0,
        }
    }

    /// True when not one call could be compared, which must not read as a pass.
    fn empty(&self) -> bool {
        self.findings.iter().all(|f| f.status == Status::Inconclusive)
    }

    pub fn verdict(&self) -> String {
        let (b, l, c, o) = (self.count(Status::Broken), self.count(Status::Lost), self.count(Status::Changed), self.count(Status::Opened));
        let calls = |n: usize| format!("{n} call{}", if n == 1 { "" } else { "s" });
        if self.setup_error.is_some() {
            "The migration step fails".into()
        } else if o > 0 {
            let more = b + l;
            format!(
                "{} would lose {} signature check{}",
                calls(o),
                if o == 1 { "its" } else { "their" },
                if more > 0 { format!(", and {} would break or lose data", calls(more)) } else { String::new() }
            )
        } else if b > 0 && l > 0 {
            format!("{} would break and {l} would lose data", calls(b))
        } else if b > 0 {
            format!("{} would break", calls(b))
        } else if l > 0 {
            format!("{} would lose data", calls(l))
        } else if self.findings.iter().any(|f| matches!(f.cause, Some(Cause::Rule { .. }))) {
            format!("{} would go against your rules", calls(self.findings.iter().filter(|f| f.bad()).count()))
        } else if self.findings.iter().any(Finding::bad) {
            format!("{} would be off by a power of ten", calls(self.findings.iter().filter(|f| f.bad()).count()))
        } else if self.strict && c > 0 {
            format!("{} would answer differently", calls(c))
        } else if self.empty() {
            "Nothing could be compared".into()
        } else if !self.untested_rules.is_empty() {
            "A rule of yours was not tested".into()
        } else {
            "No break found in what was rehearsed".into()
        }
    }

    pub fn gaps(&self) -> Vec<String> {
        let mut g = vec![];
        if !self.untested.is_empty() {
            g.push(format!("{} of {} functions were not exercised: {}.", self.untested.len(), self.functions_total, self.untested.join(", ")));
        }
        if !self.untested_rules.is_empty() {
            g.push(format!("No call tested these rules: {}. Name one with --call.", self.untested_rules.join(", ")));
        }
        let i = self.count(Status::Inconclusive);
        if i > 0 {
            g.push(format!("{i} calls already fail on the current code, so they show nothing about the new code."));
        }
        if self.replayed == 0 {
            g.push("No real transactions were replayed.".into());
        } else if self.replay_truncated {
            g.push(format!("Only {} recent calls were replayed. There is more traffic than that.", self.replayed));
        }
        if self.archived > 0 {
            g.push(format!("{} of {} data entries are archived and may need restoring first.", self.archived, self.data_entries));
        }
        if !self.stale_entries.is_empty() && !self.failed() {
            g.push(format!("{} stored entries do not match the new types, yet no rehearsed call failed on them. Look at them before you upgrade.", self.stale_entries.len()));
        }
        g.push("Only entries these calls read were checked, not everything the contract has stored.".into());
        g.push(match self.guarded.len() {
            0 => "Replays run on today's state with signatures assumed valid. No function that asks for a signature could be compared.".into(),
            n => format!(
                "Replays run on today's state with signatures assumed valid. Whether the new code still asks for a signature was compared for {n} {}: {}.",
                if n == 1 { "function" } else { "functions" },
                self.guarded.join(", ")
            ),
        });
        let dear: Vec<_> = self
            .findings
            .iter()
            .filter_map(|f| f.cost.filter(|c| c.1 > 2_000_000 && c.1 >= c.0 * 2 && c.0 > 0).map(|c| format!("{} ({:.1} times)", f.function, c.1 as f64 / c.0 as f64)))
            .collect();
        if !dear.is_empty() {
            g.push(format!("These calls would cost at least twice the processor instructions: {}.", dear.join(", ")));
        }
        g
    }

    /// What the command line shows.
    pub fn text(&self) -> String {
        let mut s = String::new();
        s += &line!("{}", self.verdict());
        s += &line!("{} on {} at ledger {}", self.contract, self.network, self.ledger);
        s += &line!(
            "{} calls compared: {} broken, {} losing data, {} unguarded, {} changed, {} same, {} fixed, {} inconclusive\n",
            self.findings.len(),
            self.count(Status::Broken),
            self.count(Status::Lost),
            self.count(Status::Opened),
            self.count(Status::Changed),
            self.count(Status::Same),
            self.count(Status::Fixed),
            self.count(Status::Inconclusive)
        );
        if let Some(e) = &self.setup_error {
            s += &line!("  migration: {e}\n");
        }
        for f in self.findings.iter().filter(|f| f.status == Status::Broken) {
            s += &line!("  BREAKS {}.{}", short(&f.contract), f.function);
            s += &line!("         {}", f.cause.as_ref().map(|c| c.text()).unwrap_or_default());
            s += &line!("         was: {}", cut(&f.before, 100));
        }
        for f in self.findings.iter().filter(|f| f.status == Status::Lost) {
            s += &line!("  LOSES DATA {}.{}: {} is now {}", short(&f.contract), f.function, cut(&f.before, 60), cut(&f.after, 60));
            s += &line!("         {}", f.cause.as_ref().map(|c| c.text()).unwrap_or_default());
        }
        for f in self.findings.iter().filter(|f| f.status == Status::Opened) {
            s += &line!("  OPENS {}.{}", short(&f.contract), f.function);
            s += &line!("         {}", f.cause.as_ref().map(|c| c.text()).unwrap_or_default());
        }
        for f in self.findings.iter().filter(|f| f.status == Status::Changed) {
            s += &line!("  CHANGED {}.{}: {} is now {}", short(&f.contract), f.function, cut(&f.before, 60), cut(&f.after, 60));
            if let Some(c) = &f.cause {
                s += &line!("         {}", c.text());
            }
        }
        for f in &self.fixes {
            s += &line!("\nA starting point for a fix:\n");
            f.lines().for_each(|l| s += &line!("  {l}"));
        }
        s += &line!("\nNot covered:");
        for g in self.gaps() {
            s += &line!("  {}", cut(&g, 400));
        }
        s
    }

    pub fn markdown(&self) -> String {
        let md = |s: &str| cut(s, 160).replace('|', "\\|").replace('`', "'").replace('<', "&lt;").replace('\n', " ");
        let mut s = format!("## Prova: {}\n\n`{}` on {} at ledger {}. {} calls compared.\n\n", self.verdict(), self.contract, self.network, self.ledger, self.findings.len());
        if let Some(e) = &self.setup_error {
            s += &format!("Migration step: {}\n\n", md(e));
        }
        if self.failed() && self.findings.iter().any(|f| self.fails(f)) {
            s += "| Call | Why | Found by |\n|---|---|---|\n";
            for f in self.findings.iter().filter(|f| self.fails(f)) {
                s += &format!(
                    "| `{}.{}` | {} | {} |\n",
                    short(&f.contract),
                    f.function,
                    md(&f.cause.as_ref().map(|c| c.text()).unwrap_or_else(|| format!("{} is now {}", f.before, f.after))),
                    md(&f.source)
                );
            }
            s += "\n";
        }
        s += "**Not covered**\n\n";
        for g in self.gaps() {
            s += &format!("- {}\n", md(&g));
        }
        s
    }

    /// The report plus its verdict and the reason for each finding in words.
    pub fn json(&self) -> serde_json::Value {
        let mut v = serde_json::to_value(self).unwrap();
        v["summary"] = serde_json::json!({ "verdict": self.verdict(), "failed": self.failed(), "not_covered": self.gaps() });
        for (f, out) in self.findings.iter().zip(v["findings"].as_array_mut().unwrap()) {
            out["why"] = f.cause.as_ref().map(|c| c.text()).into();
        }
        v
    }

    pub fn html(&self) -> String {
        let data = serde_json::json!({ "report": self, "verdict": self.verdict(), "gaps": self.gaps(), "failed": self.failed(), "empty": self.empty(),
            "stale": self.stale_entries.iter().map(|c| c.text()).collect::<Vec<_>>(), "causes": self.findings.iter().map(|f| f.cause.as_ref().map(|c| c.text())).collect::<Vec<_>>() });
        include_str!("report.html").replace("__DATA__", &data.to_string().replace('<', "\\u003c"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(statuses: &[Status]) -> Report {
        let finding = |s: &Status| Finding {
            contract: "C".into(),
            function: "f".into(),
            args: vec![],
            source: "</script><b>|`x".into(),
            status: *s,
            before: "1".into(),
            after: "2".into(),
            cost: None,
            cause: (*s == Status::Broken).then(|| Cause::Other { message: "a|b <img>".into() }),
        };
        Report {
            title: "t".into(),
            strict: false,
            fixes: vec![],
            contract: "C".into(),
            network: "testnet".into(),
            ledger: 1,
            rehearsed_at: 0,
            old_hash: "a".into(),
            new_hash: "b".into(),
            assumed: vec![],
            after_upgrade: vec![],
            setup_error: None,
            type_changes: vec![],
            removed_functions: vec![],
            stale_entries: vec![],
            functions_total: 1,
            untested: vec![],
            dependents: vec![],
            data_entries: 0,
            archived: 0,
            transactions_seen: 0,
            replayed: 0,
            replay_truncated: false,
            guarded: vec![],
            rules: vec![],
            untested_rules: vec![],
            findings: statuses.iter().map(finding).collect(),
        }
    }

    #[test]
    fn exit_codes() {
        assert_eq!(report(&[Status::Same, Status::Changed]).exit_code(), 0);
        assert_eq!(report(&[Status::Same, Status::Broken]).exit_code(), 1);
        assert_eq!(report(&[]).exit_code(), 2);
        assert_eq!(report(&[Status::Inconclusive]).exit_code(), 2);
    }

    #[test]
    fn lost_data_fails_and_strict_fails_on_any_change() {
        assert_eq!(report(&[Status::Same, Status::Lost]).exit_code(), 1);
        let mut r = report(&[Status::Changed]);
        assert_eq!(r.exit_code(), 0);
        r.strict = true;
        assert_eq!(r.exit_code(), 1);
    }

    #[test]
    fn failed_migration_fails_the_rehearsal() {
        let mut r = report(&[Status::Same]);
        r.setup_error = Some("no".into());
        assert_eq!(r.exit_code(), 1);
    }

    #[test]
    fn never_claims_safety_and_always_lists_gaps() {
        let r = report(&[Status::Same]);
        assert!(!r.verdict().to_lowercase().contains("safe"));
        assert!(r.gaps().len() >= 2);
    }

    #[test]
    fn chain_data_cannot_escape_the_report() {
        let r = report(&[Status::Broken]);
        assert!(!r.html().contains("</script><b>"));
        assert!(r.markdown().contains("a\\|b &lt;img>"));
    }
}
