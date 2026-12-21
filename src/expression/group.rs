use std::{
    fmt::{Debug, Result},
    rc::Rc,
};

use crate::{core::parser::Parser, parser::ext::ParserExt};

#[derive(Clone, Debug)]
pub struct ExpressionGroup<T> {
    pub(crate) prefixes: Vec<Rc<dyn Parser<UnaryOp<T>>>>,
    pub(crate) postfixes: Vec<Rc<dyn Parser<UnaryOp<T>>>>,
    pub(crate) rights: Vec<Rc<dyn Parser<BinaryOp<T>>>>,
    pub(crate) lefts: Vec<Rc<dyn Parser<BinaryOp<T>>>>,
    pub(crate) optional_value: Option<T>,
}

impl<T: Debug + 'static> ExpressionGroup<T> {
    pub(crate) fn new() -> Self {
        Self {
            prefixes: Vec::new(),
            postfixes: Vec::new(),
            rights: Vec::new(),
            lefts: Vec::new(),
            optional_value: None,
        }
    }

    pub fn prefix<O: Debug + 'static>(&mut self, op: impl Parser<O> + 'static, f: fn(&O, &T) -> T) {
        let p = op.map(move |operator| UnaryOp(Box::new(move |value: &T| f(&operator, value))));
        self.prefixes.push(Rc::new(p));
    }

    pub fn postfix<O: Debug + 'static>(
        &mut self,
        op: impl Parser<O> + 'static,
        f: fn(&T, &O) -> T,
    ) {
        let p = op.map(move |operator| UnaryOp(Box::new(move |value: &T| f(value, &operator))));
        self.postfixes.push(Rc::new(p));
    }

    pub fn right<O: Debug + 'static>(
        &mut self,
        op: impl Parser<O> + 'static,
        f: fn(&T, &O, &T) -> T,
    ) {
        let p = op.map(move |operator| BinaryOp(Box::new(move |l, r| f(l, &operator, r))));
        self.rights.push(Rc::new(p));
    }

    pub fn left<O: Debug + 'static>(
        &mut self,
        op: impl Parser<O> + 'static,
        f: fn(&T, &O, &T) -> T,
    ) {
        let p = op.map(move |operator| BinaryOp(Box::new(move |l, r| f(l, &operator, r))));
        self.lefts.push(Rc::new(p));
    }

    pub fn optional(&mut self, value: T)
    where
        T: Clone + 'static,
    {
        assert!(
            self.optional_value.is_none(),
            "At most one optional value expected"
        );
        self.optional_value = Some(value);
    }
}

type UnaryBox<T> = Box<dyn FnOnce(&T) -> T>;

pub struct UnaryOp<T>(UnaryBox<T>);

impl<T> Debug for UnaryOp<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        f.write_str("<unary operation>")
    }
}

impl<T> UnaryOp<T> {
    pub(super) fn call(self, value: &T) -> T {
        self.0(value)
    }
}

type BinaryBox<T> = Box<dyn FnOnce(&T, &T) -> T>;

pub struct BinaryOp<T>(BinaryBox<T>);

impl<T> Debug for BinaryOp<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        f.write_str("<binary operation>")
    }
}

impl<T> BinaryOp<T> {
    pub(super) fn call(self, left: &T, right: &T) -> T {
        self.0(left, right)
    }
}
