//! Dart's `environment.dart`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::{self, Debug, Formatter};

use super::value::{LispError, Name, Value};

/// Where every environment's bindings live. A lambda keeps the environment it was made in, and an
/// environment can bind that lambda, so holding environments by `Rc` would make cycles that are
/// never freed. Here a lambda keeps only an [`EnvId`], an index into the heap, so dropping the heap
/// frees every environment and every function in them. Dart's garbage collector frees them as soon
/// as they're unreachable; this frees nothing until the heap is dropped. A list made circular with
/// `car!` or `cdr!` is still an `Rc` cycle and still leaks.
#[derive(Default)]
pub struct Heap {
    frames: RefCell<Vec<Frame>>,
}

impl Heap {
    pub fn new() -> Heap {
        Heap::default()
    }
}

/// One environment's bindings, and the environment it's nested in.
struct Frame {
    owner: Option<EnvId>,
    bindings: HashMap<Name, Value>,
}

/// An environment's place in its [`Heap`]. It means nothing in another heap.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EnvId(usize);

/// A scope of bindings, with the scope it's nested in: an [`EnvId`] and the [`Heap`] it's in.
///
/// Each method borrows the heap only until it returns, since evaluating can make new
/// environments, and so needs to borrow it mutably, at any time.
#[derive(Clone, Copy)]
pub struct Environment<'h> {
    heap: &'h Heap,
    id: EnvId,
}

impl<'h> Environment<'h> {
    /// A new environment in `heap`, nested in `owner`, which must be in `heap` too.
    pub fn new(heap: &'h Heap, owner: Option<Environment<'h>>) -> Environment<'h> {
        let mut frames = heap.frames.borrow_mut();
        frames.push(Frame {
            owner: owner.map(|owner| owner.id),
            bindings: HashMap::new(),
        });
        Environment {
            heap,
            id: EnvId(frames.len() - 1),
        }
    }

    /// The environment `id` in `heap`, for a function that kept only the id.
    pub fn at(heap: &'h Heap, id: EnvId) -> Environment<'h> {
        Environment { heap, id }
    }

    pub fn id(self) -> EnvId {
        self.id
    }

    pub fn heap(self) -> &'h Heap {
        self.heap
    }

    /// A new environment nested in this one.
    pub fn create(self) -> Environment<'h> {
        Environment::new(self.heap, Some(self))
    }

    /// The value bound to `key` here or in an owner: dart's `operator []`.
    pub fn get(self, key: &Name) -> Result<Value, LispError> {
        let frames = self.heap.frames.borrow();
        let mut id = self.id;
        loop {
            let frame = &frames[id.0];
            if let Some(value) = frame.bindings.get(key) {
                return Ok(value.clone());
            }
            match frame.owner {
                Some(owner) => id = owner,
                None => return Err(invalid_binding(key)),
            }
        }
    }

    /// Changes the binding of `key` where it's defined, here or in an owner, and returns `value`:
    /// dart's `operator []=`.
    pub fn set(self, key: &Name, value: Value) -> Result<Value, LispError> {
        let mut frames = self.heap.frames.borrow_mut();
        let mut id = self.id;
        loop {
            let frame = &mut frames[id.0];
            if let Some(slot) = frame.bindings.get_mut(key) {
                *slot = value.clone();
                return Ok(value);
            }
            match frame.owner {
                Some(owner) => id = owner,
                None => return Err(invalid_binding(key)),
            }
        }
    }

    /// Binds `key` to `value` in this environment and returns `value`.
    pub fn define(self, key: Name, value: Value) -> Value {
        self.heap.frames.borrow_mut()[self.id.0]
            .bindings
            .insert(key, value.clone());
        value
    }

    pub fn keys(self) -> Vec<Name> {
        self.heap.frames.borrow()[self.id.0]
            .bindings
            .keys()
            .cloned()
            .collect()
    }

    pub fn owner(self) -> Option<Environment<'h>> {
        let owner = self.heap.frames.borrow()[self.id.0].owner;
        owner.map(|id| Environment::at(self.heap, id))
    }
}

impl Debug for Environment<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "Environment({})", self.id.0)
    }
}

fn invalid_binding(key: &Name) -> LispError {
    LispError::Argument(format!("Unknown binding for {key}"))
}
