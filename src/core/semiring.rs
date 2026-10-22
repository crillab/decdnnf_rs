//! Semirings used to evaluate decision-DNNF formulae.
//!
//! A semiring provides the two binary operations used when evaluating a
//! decision-DNNF: a *sum* operation (used to combine the models) and a *product* operation (used to combine the literal weights).
//! Different semirings give rise to different model counting
//! queries; see [`Semiring`] for details.
use rug::Integer;

/// An algebraic structure providing the operations needed to evaluate a
/// decision-DNNF.
///
/// The trait abstracts over two binary operations together with their
/// identities:
///
/// * [`sum`](Semiring::sum), with identity [`sum_identity`](Semiring::sum_identity),
///   is used to aggregate the values associated with models.
/// * [`product`](Semiring::product), with identity
///   [`product_identity`](Semiring::product_identity), is used to combine the
///   values of literal weights.
///
/// Values are represented as arbitrary-precision integers ([`Integer`]), so
/// results never overflow. Implementations must satisfy the usual semiring
/// axioms (associativity and commutativity of `sum`, distributivity of
/// `product` over `sum`, and the identity laws).
pub trait Semiring {
    /// Combines two values using the sum operation.
    fn sum(&self, a: &Integer, b: &Integer) -> Integer;

    /// Returns the identity element for [`sum`](Semiring::sum) as an owned
    /// value.
    fn sum_identity(&self) -> Integer;

    /// Returns the identity element for [`sum`](Semiring::sum) as a reference.
    fn sum_identity_ref(&self) -> &Integer;

    /// Combines two values using the product operation.
    fn product(&self, a: &Integer, b: &Integer) -> Integer;

    /// Returns the identity element for [`product`](Semiring::product) as an
    /// owned value.
    fn product_identity(&self) -> Integer;

    /// Returns the identity element for [`product`](Semiring::product) as a
    /// reference.
    fn product_identity_ref(&self) -> &Integer;
}

/// Reduces an owned iterator of values to a single value using the sum
/// operation of the given semiring.
///
/// Starts from the sum identity and folds the items left to right. Returns the
/// sum identity if the iterator is empty.
pub fn iter_sum<I>(semiring: &dyn Semiring, items: I) -> Integer
where
    I: IntoIterator<Item = Integer>,
{
    let mut result = semiring.sum_identity();
    for item in items {
        result = semiring.sum(&result, &item);
    }
    result
}

/// Reduces an iterator of references to values to a single value using the sum
/// operation of the given semiring.
///
/// Behaves like [`iter_sum`] but borrows the items instead of taking ownership.
pub fn iter_sum_by_ref<'a, I>(semiring: &dyn Semiring, items: I) -> Integer
where
    I: IntoIterator<Item = &'a Integer>,
{
    let mut result = semiring.sum_identity();
    for item in items {
        result = semiring.sum(&result, item);
    }
    result
}

/// Reduces an owned iterator of values to a single value using the product
/// operation of the given semiring.
///
/// Starts from the product identity and folds the items left to right. Returns
/// the product identity if the iterator is empty.
pub fn iter_product<I>(semiring: &dyn Semiring, items: I) -> Integer
where
    I: IntoIterator<Item = Integer>,
{
    let mut result = semiring.product_identity();
    for item in items {
        result = semiring.product(&result, &item);
    }
    result
}

/// Reduces an iterator of references to values to a single value using the
/// product operation of the given semiring.
///
/// Behaves like [`iter_product`] but borrows the items instead of taking
/// ownership.
pub fn iter_product_by_ref<'a, I>(semiring: &dyn Semiring, items: I) -> Integer
where
    I: IntoIterator<Item = &'a Integer>,
{
    let mut result = semiring.product_identity();
    for item in items {
        result = semiring.product(&result, item);
    }
    result
}

static INTEGER_ZERO: Integer = Integer::ZERO;

/// The semiring of natural numbers, corresponding to model counting.
///
/// `sum` is integer addition, `product` is integer multiplication, and the
/// identities are `0` and `1` respectively. Evaluating a decision-DNNF over
/// this semiring counts the number of satisfying assignments (models) of the
/// represented formula.
#[derive(Default)]
pub struct NaturalSemiring;

impl Semiring for NaturalSemiring {
    fn sum(&self, a: &Integer, b: &Integer) -> Integer {
        (a + b).into()
    }

    fn sum_identity(&self) -> Integer {
        Integer::ZERO
    }

    fn sum_identity_ref(&self) -> &Integer {
        &INTEGER_ZERO
    }

    fn product(&self, a: &Integer, b: &Integer) -> Integer {
        (a * b).into()
    }

    fn product_identity(&self) -> Integer {
        Integer::ONE.into()
    }

    fn product_identity_ref(&self) -> &Integer {
        Integer::ONE
    }
}
