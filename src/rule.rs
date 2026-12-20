//! Your own rules: answers that must not move, or only a little.
use crate::explain::Cause;
use crate::report::{Finding, Status};

/// NAME, or NAME=2% for a number that may move by that much.
pub struct Rule {
    pub text: String,
    function: String,
    percent: f64,
}

pub fn parse(s: &str) -> Result<Rule, String> {
    let (function, percent) = match s.trim().split_once('=') {
        None => (s.trim(), 0.0),
        Some((f, p)) => (f.trim(), p.trim().trim_end_matches('%').trim().parse::<f64>().ok().filter(|p| p.is_finite() && *p >= 0.0).ok_or(format!("{s}: write NAME or NAME=2%"))?),
    };
    if function.is_empty() {
        return Err(format!("{s}: write NAME or NAME=2%"));
    }
    Ok(Rule { text: s.trim().into(), function: function.into(), percent })
}

impl Rule {
    /// This rule was really tested by the call.
    pub fn tested(&self, f: &Finding) -> bool {
        f.function == self.function && !matches!(f.status, Status::Inconclusive | Status::Fixed)
    }

    fn holds(&self, before: &str, after: &str) -> bool {
        match (before.parse::<i128>(), after.parse::<i128>()) {
            (Ok(a), Ok(b)) if a != 0 => (b as f64 - a as f64).abs() <= (a as f64).abs() * self.percent / 100.0,
            _ => before == after,
        }
    }

    /// Marks an answer that moved too far. One that already fails keeps its reason.
    pub fn apply(&self, f: &mut Finding) {
        if f.function == self.function && f.status == Status::Changed && !f.bad() && !self.holds(&f.before, &f.after) {
            f.cause = Some(Cause::Rule { rule: self.text.clone() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_may_move_only_as_far_as_the_rule_says() {
        let r = parse("price = 2%").unwrap();
        assert!(r.holds("1000", "1020") && r.holds("-1000", "-980"));
        assert!(!r.holds("1000", "1021") && !r.holds("0", "1"));
        let exact = parse("total_supply").unwrap();
        assert!(exact.holds("5", "5") && !exact.holds("5", "6"));
        assert!(exact.holds("[1, 2]", "[1, 2]") && !r.holds("[1, 2]", "[1, 3]"));
        assert!(parse("=1").is_err() && parse("price=-1").is_err() && parse("price=lots").is_err());
    }
}
