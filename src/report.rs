use crate::explain::{Cause, TypeChange};
use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Broken,
    Changed,
    Same,
    Fixed,
    /// The call already fails on the current code, so it says nothing about the new code.
    Inconclusive,
}

#[derive(Serialize)]
pub struct Finding {
    pub contract: String,
    pub function: String,
    pub args: Vec<String>,
    pub source: String,
    pub status: Status,
    pub before: String,
    pub after: String,
    pub cause: Option<Cause>,
}

#[derive(Serialize)]
pub struct Report {
    pub title: String,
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
    pub findings: Vec<Finding>,
}

fn short(s: &str) -> String {
    if s.len() == 56 && s.is_ascii() { format!("{}...{}", &s[..5], &s[52..]) } else { s.into() }
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() > n { s.chars().take(n).collect::<String>() + "..." } else { s.into() }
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
            Cause::MissingFunction { contract, function } => format!("{} no longer has the function {function}.", short(contract)),
            Cause::ContractError { message } => format!("The new code stopped with {message}."),
            Cause::Other { message } => format!("{message}."),
        }
    }
}

impl Report {
    pub fn count(&self, s: Status) -> usize {
        self.findings.iter().filter(|f| f.status == s).count()
    }

    pub fn failed(&self) -> bool {
        self.setup_error.is_some() || self.count(Status::Broken) > 0
    }

    pub fn exit_code(&self) -> i32 {
        match (self.failed(), self.empty()) {
            (true, _) => 1,
            (_, true) => 2,
            _ => 0,
        }
    }

    /// True when not one call could be compared, which must not read as a pass.
    fn empty(&self) -> bool {
        self.findings.iter().all(|f| f.status == Status::Inconclusive)
    }

    pub fn verdict(&self) -> String {
        let b = self.count(Status::Broken);
        if self.setup_error.is_some() {
            "The migration step fails".into()
        } else if b > 0 {
            format!("{b} call{} would break", if b == 1 { "" } else { "s" })
        } else if self.empty() {
            "Nothing could be compared".into()
        } else {
            "No break found in what was rehearsed".into()
        }
    }

    pub fn gaps(&self) -> Vec<String> {
        let mut g = vec![];
        if !self.untested.is_empty() {
            g.push(format!("{} of {} functions were not exercised: {}.", self.untested.len(), self.functions_total, self.untested.join(", ")));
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
        g.push("Only entries these calls read were checked, not everything the contract has stored.".into());
        g.push("Replays run on today's state with signatures assumed valid. Who may call what is not tested.".into());
        g
    }

    pub fn print(&self) {
        println!("{}", self.verdict());
        println!("{} on {} at ledger {}", self.contract, self.network, self.ledger);
        println!("{} calls compared: {} broken, {} changed, {} same, {} fixed, {} inconclusive\n", self.findings.len(),
            self.count(Status::Broken), self.count(Status::Changed), self.count(Status::Same), self.count(Status::Fixed), self.count(Status::Inconclusive));
        if let Some(e) = &self.setup_error {
            println!("  migration: {e}\n");
        }
        for f in self.findings.iter().filter(|f| f.status == Status::Broken) {
            println!("  BREAKS {}.{}", short(&f.contract), f.function);
            println!("         {}", f.cause.as_ref().map(|c| c.text()).unwrap_or_default());
            println!("         was: {}", cut(&f.before, 100));
        }
        for f in self.findings.iter().filter(|f| f.status == Status::Changed) {
            println!("  CHANGED {}.{}: {} is now {}", short(&f.contract), f.function, cut(&f.before, 60), cut(&f.after, 60));
        }
        println!("\nNot covered:");
        for g in self.gaps() {
            println!("  {}", cut(&g, 400));
        }
    }

    pub fn markdown(&self) -> String {
        let md = |s: &str| cut(s, 160).replace('|', "\\|").replace('`', "'").replace('<', "&lt;").replace('\n', " ");
        let mut s = format!("## Prova: {}\n\n`{}` on {} at ledger {}. {} calls compared.\n\n", self.verdict(), self.contract, self.network, self.ledger, self.findings.len());
        if let Some(e) = &self.setup_error {
            s += &format!("Migration step: {}\n\n", md(e));
        }
        if self.count(Status::Broken) > 0 {
            s += "| Breaks | Why | Found by |\n|---|---|---|\n";
            for f in self.findings.iter().filter(|f| f.status == Status::Broken) {
                s += &format!("| `{}.{}` | {} | {} |\n", short(&f.contract), f.function, md(&f.cause.as_ref().map(|c| c.text()).unwrap_or_default()), md(&f.source));
            }
            s += "\n";
        }
        s += "**Not covered**\n\n";
        for g in self.gaps() {
            s += &format!("- {}\n", md(&g));
        }
        s
    }

    pub fn html(&self) -> String {
        let data = serde_json::json!({ "report": self, "verdict": self.verdict(), "gaps": self.gaps(), "failed": self.failed(), "empty": self.empty(),
            "causes": self.findings.iter().map(|f| f.cause.as_ref().map(|c| c.text())).collect::<Vec<_>>() });
        include_str!("report.html").replace("__DATA__", &data.to_string().replace('<', "\\u003c"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(statuses: &[Status]) -> Report {
        let finding = |s: &Status| Finding {
            contract: "C".into(), function: "f".into(), args: vec![], source: "</script><b>|`x".into(), status: *s,
            before: "1".into(), after: "2".into(), cause: (*s == Status::Broken).then(|| Cause::Other { message: "a|b <img>".into() }),
        };
        Report {
            title: "t".into(), contract: "C".into(), network: "testnet".into(), ledger: 1, rehearsed_at: 0, old_hash: "a".into(), new_hash: "b".into(),
            assumed: vec![], after_upgrade: vec![], setup_error: None, type_changes: vec![], removed_functions: vec![], stale_entries: vec![],
            functions_total: 1, untested: vec![], dependents: vec![], data_entries: 0, archived: 0, transactions_seen: 0, replayed: 0,
            replay_truncated: false, findings: statuses.iter().map(finding).collect(),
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
