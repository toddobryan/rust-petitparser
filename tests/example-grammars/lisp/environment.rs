//! Dart's `environment.dart`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::value::{LispError, Name, Value};

/// A scope of bindings, with the scope it's nested in. A lambda keeps the environment it was made
/// in, so an environment that binds a lambda made in it is an `Rc` cycle and is never freed. Dart's
/// garbage collector frees it; for an example that runs scripts and exits, that's fine.
pub struct Environment {
    owner: Option<Rc<Environment>>,
    bindings: RefCell<HashMap<Name, Value>>,
}

impl Environment {
    pub fn new(owner: Option<Rc<Environment>>) -> Rc<Environment> {
        Rc::new(Environment {
            owner,
            bindings: RefCell::new(HashMap::new()),
        })
    }

    /// A new environment nested in this one.
    pub fn create(self: &Rc<Self>) -> Rc<Environment> {
        Environment::new(Some(self.clone()))
    }

    /// The value bound to `key` here or in an owner: dart's `operator []`.
    pub fn get(&self, key: &Name) -> Result<Value, LispError> {
        let mut env = self;
        loop {
            if let Some(value) = env.bindings.borrow().get(key) {
                return Ok(value.clone());
            }
            match &env.owner {
                Some(owner) => env = owner,
                None => return Err(invalid_binding(key)),
            }
        }
    }

    /// Changes the binding of `key` where it's defined, here or in an owner, and returns `value`:
    /// dart's `operator []=`.
    pub fn set(&self, key: &Name, value: Value) -> Result<Value, LispError> {
        let mut env = self;
        loop {
            if let Some(slot) = env.bindings.borrow_mut().get_mut(key) {
                *slot = value.clone();
                return Ok(value);
            }
            match &env.owner {
                Some(owner) => env = owner,
                None => return Err(invalid_binding(key)),
            }
        }
    }

    /// Binds `key` to `value` in this environment and returns `value`.
    pub fn define(&self, key: Name, value: Value) -> Value {
        self.bindings.borrow_mut().insert(key, value.clone());
        value
    }

    pub fn keys(&self) -> Vec<Name> {
        self.bindings.borrow().keys().cloned().collect()
    }

    pub fn owner(&self) -> Option<&Rc<Environment>> {
        self.owner.as_ref()
    }
}

fn invalid_binding(key: &Name) -> LispError {
    LispError::Argument(format!("Unknown binding for {key}"))
}
