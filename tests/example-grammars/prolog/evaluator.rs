use std::{collections::HashMap, fmt::Display};

use indexmap::IndexMap;
use rust_petitparser::prelude::*;

use crate::prolog::{
    ast::{Rule, Term},
    parser::PrologGrammar,
};

pub struct Database {
    rules: IndexMap<String, Vec<Rule>>,
}

impl Database {
    pub fn parse(source: &str) -> Result<Self, Failure> {
        let output = PrologGrammar::new().parse(source)?;

        let mut map: IndexMap<String, Vec<Rule>> = IndexMap::default();
        for rule in output.value {
            map.entry(rule.head.name.clone()).or_default().push(rule)
        }
        Ok(Self { rules: map })
    }

    pub fn query(&self, goal: &Term) -> Vec<Term> {
        let mut ids: HashMap<String, usize> = HashMap::new();
        let goal = goal.clone().number(&mut ids);
        self.solve(&goal)
    }

    pub(super) fn solve(&self, goal: &Term) -> Vec<Term> {
        self.rules
            .get(&goal.name)
            .into_iter()
            .flatten()
            .flat_map(|rule| rule.query(self, goal))
            .collect()
    }
}

impl Display for Database {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let groups: Vec<String> = self
            .rules
            .values()
            .map(|rules| {
                rules
                    .iter()
                    .map(|rule| rule.to_string())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .collect();
        f.write_str(&groups.join("\n\n"))
    }
}
