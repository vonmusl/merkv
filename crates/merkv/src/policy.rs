//! Writer policies and validators (`specs/002-collections` FR-002 to FR-004): who may write which
//! keys, and which values a collection accepts. Each is an interface the application may implement;
//! merkv ships the policies *none*, *own key*, *authors* and *function*. A policy or a validator that
//! panics or fails has refused: a collection never keeps what was not allowed.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::entry::View;
use crate::short;

/// Why a policy or a validator refused, in its own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The reason, for the application and the author.
    pub reason: String,
}

impl Refusal {
    /// A refusal for `reason`.
    pub fn new(reason: impl Into<String>) -> Refusal {
        Refusal { reason: reason.into() }
    }
}

impl fmt::Display for Refusal {
    /// The reason.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

/// Who may write which keys of a collection (FR-002): given an author's key and a key, allows the
/// write or refuses it with a reason.
pub trait WriterPolicy: Send + Sync + 'static {
    /// Allows `author` to write `key`, or refuses.
    fn allows(&self, author: &[u8; 32], key: &[u8]) -> Result<(), Refusal>;
}

/// Which entries a collection accepts (FR-004): given the whole entry — key, value, author and stamp —
/// accepts it or refuses it with a reason.
pub trait Validator: Send + Sync + 'static {
    /// Accepts `entry`, or refuses it.
    fn validates(&self, entry: &View<'_>) -> Result<(), Refusal>;
}

/// An author the policy *authors* allows: on every key, or only on the keys under a prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    /// The author's Ed25519 public key.
    pub author: [u8; 32],
    /// The prefix its keys must begin with; none allows every key.
    pub prefix: Option<Vec<u8>>,
}

/// The writer policy function of [`Policy::Function`].
pub type PolicyFunction = Box<dyn Fn(&[u8; 32], &[u8]) -> Result<(), Refusal> + Send + Sync>;

/// The writer policies merkv ships (FR-003).
pub enum Policy {
    /// Refuses every write: the policy of a collection given no other.
    None,
    /// Allows an author only the keys that begin with its own 32-byte key: each member writes only
    /// its own record.
    OwnKey,
    /// Allows the authors named, each on every key or under its prefix.
    Authors(Vec<Grant>),
    /// Asks a function the application gives.
    Function(PolicyFunction),
}

impl WriterPolicy for Policy {
    /// Judges the write by the policy's rule.
    fn allows(&self, author: &[u8; 32], key: &[u8]) -> Result<(), Refusal> {
        match self {
            Policy::None => Err(Refusal::new("the collection's policy allows no writer")),
            Policy::OwnKey if key.starts_with(author) => Ok(()),
            Policy::OwnKey => Err(Refusal::new(format!("{} may write only keys that begin with its own key", short(author)))),
            Policy::Authors(grants) => {
                let allowed = grants.iter().any(|grant| {
                    &grant.author == author && grant.prefix.as_ref().is_none_or(|prefix| key.starts_with(prefix))
                });
                if allowed {
                    Ok(())
                } else {
                    Err(Refusal::new(format!("{} is not granted this key", short(author))))
                }
            }
            Policy::Function(function) => function(author, key),
        }
    }
}

impl fmt::Debug for Policy {
    /// Names the policy, and the grants of *authors*.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Policy::None => f.write_str("Policy::None"),
            Policy::OwnKey => f.write_str("Policy::OwnKey"),
            Policy::Authors(grants) => f.debug_tuple("Policy::Authors").field(grants).finish(),
            Policy::Function(_) => f.write_str("Policy::Function(..)"),
        }
    }
}

/// Asks `policy`, a panic counted as a refusal (FR-002): the policy is the application's code, and a
/// write it could not judge is not allowed.
pub(crate) fn ask_policy(policy: &dyn WriterPolicy, author: &[u8; 32], key: &[u8]) -> Result<(), Refusal> {
    catch_unwind(AssertUnwindSafe(|| policy.allows(author, key)))
        .unwrap_or_else(|_| Err(Refusal::new("the policy panicked, which counts as a refusal")))
}

/// Asks `validator`, a panic counted as a refusal (FR-004); with none, every value is accepted.
pub(crate) fn ask_validator(validator: Option<&dyn Validator>, entry: &View<'_>) -> Result<(), Refusal> {
    let Some(validator) = validator else {
        return Ok(());
    };
    catch_unwind(AssertUnwindSafe(|| validator.validates(entry)))
        .unwrap_or_else(|_| Err(Refusal::new("the validator panicked, which counts as a refusal")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// *none* refuses all; *own key* only the author's own keys; *authors* each named author on every
    /// key or under its prefix; *function* asks the function.
    #[test]
    fn the_shipped_policies_allow_what_they_say() {
        let me = [1; 32];
        let other = [2; 32];
        let mine = [&me[..], b"/addr"].concat();
        assert!(Policy::None.allows(&me, &mine).is_err());
        assert!(Policy::OwnKey.allows(&me, &mine).is_ok());
        assert!(Policy::OwnKey.allows(&other, &mine).is_err());
        assert!(Policy::OwnKey.allows(&me, &me[..31]).is_err());
        let authors = Policy::Authors(vec![
            Grant { author: me, prefix: None },
            Grant { author: other, prefix: Some(b"net/".to_vec()) },
        ]);
        assert!(authors.allows(&me, b"anything").is_ok());
        assert!(authors.allows(&other, b"net/mtu").is_ok());
        assert!(authors.allows(&other, b"dns/server").is_err());
        assert!(authors.allows(&[3; 32], b"net/mtu").is_err());
        let function = Policy::Function(Box::new(|_, key: &[u8]| {
            if key.len() < 4 { Ok(()) } else { Err(Refusal::new("too long")) }
        }));
        assert!(function.allows(&me, b"abc").is_ok());
        assert_eq!(function.allows(&me, b"abcd"), Err(Refusal::new("too long")));
    }

    /// A policy or a validator that panics has refused.
    #[test]
    fn a_panic_is_a_refusal() {
        let panics = Policy::Function(Box::new(|_, _| panic!("a broken policy")));
        assert!(ask_policy(&panics, &[1; 32], b"k").is_err());
        struct Broken;
        impl Validator for Broken {
            /// Panics on every entry.
            fn validates(&self, _: &View<'_>) -> Result<(), Refusal> {
                panic!("a broken validator")
            }
        }
        let view = View::new(&[0; 32], b"k", b"v", &[1; 32], Default::default());
        assert!(ask_validator(Some(&Broken), &view).is_err());
        assert!(ask_validator(None, &view).is_ok());
    }
}
