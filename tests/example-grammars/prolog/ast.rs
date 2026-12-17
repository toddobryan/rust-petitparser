use std::{
    collections::HashMap,
    fmt::Display,
    iter::zip,
    sync::atomic::{AtomicUsize, Ordering},
};

use crate::prolog::evaluator::Database;

pub type Bindings = HashMap<usize, Node>;

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

fn fresh_id() -> usize {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug)]
pub struct Variable {
    pub id: usize,
    pub name: String,
}

impl PartialEq for Variable {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Display for Variable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Var(Variable),
    Term(Term),
}

impl Node {
    fn number(self, ids: &mut HashMap<String, usize>) -> Self {
        match self {
            Node::Var(Variable { id: _, name }) => {
                let id = match name.as_str() {
                    "_" => fresh_id(),
                    _ => *ids.entry(name.clone()).or_insert_with(fresh_id),
                };
                Node::Var(Variable { id, name })
            }
            Node::Term(term) => Node::Term(term.number(ids)),
        }
    }

    fn match_node(&self, other: &Node) -> Option<Bindings> {
        match (self, other) {
            (Node::Var(Variable { id, .. }), other) => {
                let mut bindings = Bindings::new();
                if self != other {
                    bindings.insert(*id, other.clone());
                }
                Some(bindings)
            }
            (Node::Term(_), Node::Var(_)) => other.match_node(self),
            (Node::Term(t1), Node::Term(t2)) => t1.match_term(t2),
        }
    }

    fn substitute(&self, bindings: &Bindings) -> Node {
        match self {
            Node::Var(var) => match bindings.get(&var.id) {
                Some(node) => node.substitute(bindings),
                None => self.clone(),
            },
            Node::Term(term) => Node::Term(term.substitute(bindings)),
        }
    }
}

impl Display for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Node::Var(variable) => variable.fmt(f),
            Node::Term(term) => term.fmt(f),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    pub name: String,
    pub arguments: Vec<Node>,
}

impl Term {
    pub fn new(name: String, arguments: Vec<Node>) -> Self {
        assert!(
            name != ",",
            "use `Term::conjunction` to create a Term with several goals"
        );
        Self { name, arguments }
    }

    pub fn empty_body() -> Self {
        Self {
            name: "true".to_string(),
            arguments: vec![],
        }
    }

    pub fn conjunction(arguments: Vec<Term>) -> Self {
        Self {
            name: ",".to_string(),
            arguments: arguments.into_iter().map(Node::Term).collect(),
        }
    }

    pub(super) fn number(self, ids: &mut HashMap<String, usize>) -> Self {
        Self {
            arguments: self.arguments.into_iter().map(|n| n.number(ids)).collect(),
            ..self
        }
    }

    fn match_term(&self, other: &Term) -> Option<Bindings> {
        if self.name != other.name || self.arguments.len() != other.arguments.len() {
            None
        } else {
            zip(&self.arguments, &other.arguments).try_fold(Bindings::new(), |acc, (a, b)| {
                merge_bindings(acc, a.match_node(b)?)
            })
        }
    }

    pub fn substitute(&self, bindings: &Bindings) -> Term {
        Term {
            name: self.name.clone(),
            arguments: self
                .arguments
                .iter()
                .map(|node| node.substitute(bindings))
                .collect(),
        }
    }

    pub(super) fn query(&self, database: &Database) -> Vec<Term> {
        match self.name.as_str() {
            "true" => vec![self.clone()],
            "," => self.solutions(0, &Bindings::new(), database),
            _ => database.solve(self),
        }
    }

    fn solutions(&self, index: usize, bindings: &Bindings, database: &Database) -> Vec<Term> {
        if index >= self.arguments.len() {
            vec![self.substitute(bindings)]
        } else {
            let Node::Term(goal) = &self.arguments[index] else {
                unreachable!("only Terms in conjunction")
            };
            let terms = goal.substitute(bindings).query(database);
            let mut answers = vec![];
            for term in terms {
                if let Some(match_bindings) = goal.match_term(&term)
                    && let Some(merged_bindings) = merge_bindings(match_bindings, bindings.clone())
                {
                    answers.extend(self.solutions(index + 1, &merged_bindings, database));
                }
            }
            answers
        }
    }
}

/// Combines two sets of bindings, or returns `None` if they disagree about a variable.
fn merge_bindings(first: Bindings, second: Bindings) -> Option<Bindings> {
    let mut merged = first;
    for (id, node) in second {
        match merged.get(&id) {
            Some(existing) => {
                let learned = existing.match_node(&node)?;
                merged.extend(learned);
            }
            None => {
                merged.insert(id, node);
            }
        }
    }
    Some(merged)
}

impl Display for Term {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.name == "," {
            f.write_str(&join_nodes(&self.arguments))
        } else if self.arguments.is_empty() {
            f.write_str(&self.name)
        } else {
            write!(f, "{}({})", self.name, join_nodes(&self.arguments))
        }
    }
}

fn join_nodes(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub head: Term,
    pub body: Term,
}

impl Rule {
    pub fn new(head: Term, mut goals: Vec<Term>) -> Rule {
        let body = match goals.len() {
            0 => Term::empty_body(),
            1 => goals.pop().expect("we checked the length"),
            _ => Term::conjunction(goals),
        };
        let mut ids: HashMap<String, usize> = HashMap::new();
        Self {
            head: head.number(&mut ids),
            body: body.number(&mut ids),
        }
    }

    pub(super) fn query(&self, database: &Database, goal: &Term) -> Vec<Term> {
        match self.head.match_term(goal) {
            None => vec![],
            Some(bindings) => {
                let new_head = self.head.substitute(&bindings);
                let new_body = self.body.substitute(&bindings);
                new_body
                    .query(database)
                    .iter()
                    .map(|item| new_head.substitute(&new_body.match_term(item).unwrap_or_default()))
                    .collect()
            }
        }
    }
}

impl Display for Rule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} :- {}.", self.head, self.body)
    }
}
