//! Dart's `evaluator.dart`: the database, rules and nodes, and the unification-based query
//! evaluator, in Dart's order.
//!
//! Dart's `Term` has three subclasses, `True`, `Value` and `Conjunction`, which answer a query
//! and substitute differently. Here they are one `Term` struct with a private kind, made by
//! [`Term::truth`], [`Term::value`] and [`Term::conjunction`]. Dart tells variables apart by
//! object identity; here each [`Variable`] has an id, and the parser gives the variables of one
//! name in a rule the same id.

use std::collections::HashMap;
use std::fmt::{self, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::iter::zip;
use std::sync::atomic::{AtomicUsize, Ordering};

use indexmap::IndexMap;
use rust_petitparser::prelude::*;

use super::parser::{parse_rules, parse_term};

/// Variable bindings, by variable id: Dart's `Map<Variable, Node>.identity()`.
pub type Bindings = HashMap<usize, Node>;

/// Dart's `_mergeBindings`: both sets of bindings, or `None` if they disagree about a variable.
fn merge_bindings(first: Bindings, second: Bindings) -> Option<Bindings> {
    let mut result = first;
    for (id, value) in second {
        match result.get(&id) {
            Some(other) => {
                let subs = other.match_node(&value)?;
                result.extend(subs);
            }
            None => {
                result.insert(id, value);
            }
        }
    }
    Some(result)
}

/// An indexed collection of Prolog rules that can be queried, indexed by the name of each rule's
/// head.
#[derive(Debug)]
pub struct Database {
    rules: IndexMap<String, Vec<Rule>>,
}

impl Database {
    /// Parses a string of Prolog rules into a database. Dart's `Database.parse` throws where this
    /// returns the failure.
    pub fn parse(rules: &str) -> Result<Database, Failure> {
        parse_rules(rules).map(Database::new)
    }

    /// A database of `rules`. The rules of each head name keep their order, and the names keep
    /// the order they first appear in.
    pub fn new(rules: impl IntoIterator<Item = Rule>) -> Database {
        let mut map: IndexMap<String, Vec<Rule>> = IndexMap::new();
        for rule in rules {
            map.entry(rule.head.name.clone()).or_default().push(rule);
        }
        Database { rules: map }
    }

    /// The terms that satisfy `goal`. Dart's is a lazy `Iterable`; this one finds them all.
    pub fn query(&self, goal: &Term) -> Vec<Term> {
        self.rules
            .get(&goal.name)
            .into_iter()
            .flatten()
            .flat_map(|rule| rule.query(self, goal))
            .collect()
    }
}

impl Display for Database {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let groups: Vec<String> = self.rules.values().map(|rules| join(rules, "\n")).collect();
        f.write_str(&groups.join("\n\n"))
    }
}

/// A Horn clause: a `head` term and a `body` goal. A fact's body is [`Term::truth`].
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub head: Term,
    pub body: Term,
}

impl Rule {
    pub fn new(head: Term, body: Term) -> Rule {
        Rule { head, body }
    }

    /// Evaluates this rule against `database` to satisfy `goal`.
    fn query(&self, database: &Database, goal: &Term) -> Vec<Term> {
        let Some(bindings) = self.head.match_term(goal) else {
            return vec![];
        };
        let new_head = self.head.substitute(&bindings);
        let new_body = self.body.substitute(&bindings);
        new_body
            .query(database)
            .iter()
            .map(|item| new_head.substitute(&new_body.match_term(item).unwrap_or_default()))
            .collect()
    }
}

impl Display for Rule {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} :- {}.", self.head, self.body)
    }
}

/// A variable or a term: Dart's sealed `Node`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    Var(Variable),
    Term(Term),
}

impl Node {
    /// Unifies this node with `other`: the bindings that make them equal, or `None`.
    fn match_node(&self, other: &Node) -> Option<Bindings> {
        match (self, other) {
            (Node::Var(variable), other) => variable.match_node(other),
            (Node::Term(term), Node::Var(variable)) => {
                variable.match_node(&Node::Term(term.clone()))
            }
            (Node::Term(term), Node::Term(other)) => term.match_term(other),
        }
    }

    /// This node with its variables replaced by what `bindings` binds them to.
    fn substitute(&self, bindings: &Bindings) -> Node {
        match self {
            Node::Var(variable) => match bindings.get(&variable.id) {
                Some(value) => value.substitute(bindings),
                None => self.clone(),
            },
            Node::Term(term) => Node::Term(term.substitute(bindings)),
        }
    }

    /// This node with each variable but `_` taking the id of the first variable of its name in
    /// `scope`: the scope Dart's parser keeps for each rule.
    fn share_variables(self, scope: &mut HashMap<String, usize>) -> Node {
        match self {
            Node::Var(variable) if variable.name == "_" => Node::Var(variable),
            Node::Var(Variable { id, name }) => {
                let id = *scope.entry(name.clone()).or_insert(id);
                Node::Var(Variable { id, name })
            }
            Node::Term(term) => Node::Term(term.share_variables(scope)),
        }
    }
}

impl Display for Node {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Node::Var(variable) => variable.fmt(f),
            Node::Term(term) => term.fmt(f),
        }
    }
}

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

/// A named variable. Like Dart's, two variables are equal when their names are, but bindings
/// tell them apart by `id`, which stands in for Dart's object identity.
#[derive(Clone, Debug)]
pub struct Variable {
    pub id: usize,
    pub name: String,
}

impl Variable {
    /// A variable with a new id, as a new Dart `Variable` is a new object.
    pub fn new(name: impl Into<String>) -> Variable {
        Variable {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            name: name.into(),
        }
    }

    fn match_node(&self, other: &Node) -> Option<Bindings> {
        let mut bindings = Bindings::new();
        if !matches!(other, Node::Var(other) if other == self) {
            bindings.insert(self.id, other.clone());
        }
        Some(bindings)
    }
}

impl PartialEq for Variable {
    fn eq(&self, other: &Variable) -> bool {
        self.name == other.name
    }
}

impl Eq for Variable {}

impl Hash for Variable {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

impl Display for Variable {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

/// Which of Dart's term classes a [`Term`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    /// Dart's `Term`: a goal answered from the database.
    Term,
    /// Dart's `True`: a goal that answers itself.
    True,
    /// Dart's `Value`: an atom, which answers itself.
    Value,
    /// Dart's `Conjunction`: goals answered one after another.
    Conjunction,
}

/// A compound term: a functor `name` and its arguments, or one of Dart's `Term` subclasses.
///
/// Terms are equal when they're the same kind with the same name and arguments. Dart's equality
/// depends on which side asks: a `Term` named `a` with no arguments equals the `Value` `a`, but not
/// the other way round.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Term {
    name: String,
    arguments: Vec<Node>,
    kind: Kind,
}

impl Term {
    /// Parses a query into a term, its variables of one name sharing an id. Dart's `Term.parse`
    /// throws where this returns the failure.
    pub fn parse(source: &str) -> Result<Term, Failure> {
        parse_term(source)
    }

    /// A compound term: Dart's `Term(name, arguments)`.
    pub fn new(name: impl Into<String>, arguments: Vec<Node>) -> Term {
        Term {
            name: name.into(),
            arguments,
            kind: Kind::Term,
        }
    }

    /// The goal that succeeds once, with no bindings: Dart's `True()`.
    pub fn truth() -> Term {
        Term {
            name: "true".to_string(),
            arguments: vec![],
            kind: Kind::True,
        }
    }

    /// An atom: Dart's `Value(name)`.
    pub fn value(name: impl Into<String>) -> Term {
        Term {
            name: name.into(),
            arguments: vec![],
            kind: Kind::Value,
        }
    }

    /// Goals satisfied one after another: Dart's `Conjunction(goals)`.
    pub fn conjunction(goals: Vec<Term>) -> Term {
        Term {
            name: ",".to_string(),
            arguments: goals.into_iter().map(Node::Term).collect(),
            kind: Kind::Conjunction,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn arguments(&self) -> &[Node] {
        &self.arguments
    }

    /// Evaluates this term as a goal against `database`.
    pub fn query(&self, database: &Database) -> Vec<Term> {
        match self.kind {
            Kind::Term => database.query(self),
            Kind::True | Kind::Value => vec![self.clone()],
            Kind::Conjunction => self.solutions(0, Bindings::new(), database),
        }
    }

    /// The answers to a conjunction's goals from `index` on, given `bindings`.
    fn solutions(&self, index: usize, bindings: Bindings, database: &Database) -> Vec<Term> {
        let Some(arg) = self.arguments.get(index) else {
            return vec![self.substitute(&bindings)];
        };
        let Node::Term(subs) = arg.substitute(&bindings) else {
            panic!("{arg} isn't a goal");
        };
        let mut answers = vec![];
        for item in database.query(&subs) {
            if let Some(unified) = arg
                .match_node(&Node::Term(item))
                .and_then(|matched| merge_bindings(matched, bindings.clone()))
            {
                answers.extend(self.solutions(index + 1, unified, database));
            }
        }
        answers
    }

    fn match_term(&self, other: &Term) -> Option<Bindings> {
        if self.name != other.name || self.arguments.len() != other.arguments.len() {
            return None;
        }
        zip(&self.arguments, &other.arguments).try_fold(Bindings::new(), |bindings, (a, b)| {
            merge_bindings(bindings, a.match_node(b)?)
        })
    }

    /// This term with its variables replaced by what `bindings` binds them to. Like Dart's
    /// subclasses, each kind substitutes into a term of the same kind.
    fn substitute(&self, bindings: &Bindings) -> Term {
        match self.kind {
            Kind::True | Kind::Value => self.clone(),
            Kind::Term | Kind::Conjunction => Term {
                arguments: self
                    .arguments
                    .iter()
                    .map(|arg| arg.substitute(bindings))
                    .collect(),
                ..self.clone()
            },
        }
    }

    pub(super) fn share_variables(self, scope: &mut HashMap<String, usize>) -> Term {
        Term {
            arguments: self
                .arguments
                .into_iter()
                .map(|arg| arg.share_variables(scope))
                .collect(),
            ..self
        }
    }
}

impl Display for Term {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.kind == Kind::Conjunction {
            f.write_str(&join(&self.arguments, ", "))
        } else if self.arguments.is_empty() {
            f.write_str(&self.name)
        } else {
            write!(f, "{}({})", self.name, join(&self.arguments, ", "))
        }
    }
}

fn join<T: Display>(items: &[T], separator: &str) -> String {
    let items: Vec<String> = items.iter().map(T::to_string).collect();
    items.join(separator)
}
