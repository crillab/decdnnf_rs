//! Semirings used to evaluate decision-DNNF formulae.
//!
//! A semiring provides the two binary operations used when evaluating a
//! decision-DNNF: a *sum* operation and a *product* operation, each equipped
//! with its own identity element. Different semirings give rise to different
//! model counting queries over the same formula.
//!
//! The operations are generic over the type of the values being combined,
//! described by the [`SemiringItemType`] trait. For convenience this module
//! provides [`SemiringInteger`], an integer type extended with negative and
//! positive infinities, which can be used with a semiring such as the
//! [`NaturalSemiring`].

use rug::Integer;
use std::ops::{Add, Mul};

/// An algebraic structure providing the operations needed to evaluate a
/// decision-DNNF.
///
/// The trait abstracts over two binary operations, together with their
/// identity elements, acting on values of an item type `T`:
///
/// * [`sum`](Semiring::sum), with identity
///   [`sum_identity`](Semiring::sum_identity), is used to aggregate the values
///   associated with the models of a disjunction.
/// * [`product`](Semiring::product), with identity
///   [`product_identity`](Semiring::product_identity), is used to combine the
///   values of the literals and of the children of a conjunction.
///
/// Implementations must satisfy the usual semiring axioms (associativity and
/// commutativity of `sum`, distributivity of `product` over `sum`, and the
/// identity laws).
pub trait Semiring<T>
where
    T: SemiringItemType,
{
    /// Combines two values using the sum operation.
    fn sum(&self, a: &T, b: &T) -> T;

    /// Returns the identity element for [`sum`](Semiring::sum).
    fn sum_identity(&self) -> T;

    /// Combines two values using the product operation.
    fn product(&self, a: &T, b: &T) -> T;

    /// Returns the identity element for [`product`](Semiring::product).
    fn product_identity(&self) -> T;
}

/// Reduces an owned iterator of values to a single value using the sum
/// operation of the given semiring.
///
/// Starts from the sum identity and folds the items left to right. Returns the
/// sum identity if the iterator is empty.
pub fn iter_sum<I, T>(semiring: &dyn Semiring<T>, iter: I) -> T
where
    I: IntoIterator<Item = T>,
    T: SemiringItemType,
{
    let mut result = semiring.sum_identity();
    for t in iter {
        result = semiring.sum(&result, &t);
    }
    result
}

/// Reduces an iterator of references to values to a single value using the sum
/// operation of the given semiring.
///
/// Behaves like [`iter_sum`] but borrows the items instead of taking ownership.
pub fn iter_sum_by_ref<'a, I, T>(semiring: &dyn Semiring<T>, iter: I) -> T
where
    I: IntoIterator<Item = &'a T>,
    T: SemiringItemType,
    T: 'a,
{
    let mut result = semiring.sum_identity();
    for t in iter {
        result = semiring.sum(&result, t);
    }
    result
}

/// Reduces an owned iterator of values to a single value using the product
/// operation of the given semiring.
///
/// Starts from the product identity and folds the items left to right. Returns
/// the product identity if the iterator is empty.
pub fn iter_product<I, T>(semiring: &dyn Semiring<T>, iter: I) -> T
where
    I: IntoIterator<Item = T>,
    T: SemiringItemType,
{
    let mut result = semiring.product_identity();
    for t in iter {
        result = semiring.product(&result, &t);
    }
    result
}

/// Reduces an iterator of references to values to a single value using the
/// product operation of the given semiring.
///
/// Behaves like [`iter_product`] but borrows the items instead of taking
/// ownership.
pub fn iter_product_by_ref<'a, I, T>(semiring: &dyn Semiring<T>, iter: I) -> T
where
    I: IntoIterator<Item = &'a T>,
    T: SemiringItemType,
    T: 'a,
{
    let mut result = semiring.product_identity();
    for t in iter {
        result = semiring.product(&result, t);
    }
    result
}

/// The default semiring, used to count the models of a formula.
///
/// `sum` is the addition of the item type `T`, `product` is its
/// multiplication, and the identities are `T::zero()` and `T::one()`
/// respectively. Evaluating a decision-DNNF over this semiring counts the
/// number of satisfying assignments (models) of the represented formula.
#[derive(Default)]
pub struct NaturalSemiring;

impl<T> Semiring<T> for NaturalSemiring
where
    T: SemiringItemType,
{
    fn sum(&self, a: &T, b: &T) -> T {
        T::sum(a, b)
    }

    fn sum_identity(&self) -> T {
        T::zero()
    }

    fn product(&self, a: &T, b: &T) -> T {
        T::product(a, b)
    }

    fn product_identity(&self) -> T {
        T::one()
    }
}

/// The operations that the item type of a [`Semiring`] must support.
///
/// An item type provides the two binary operations (sum and product) together
/// with their identity elements. The [`NaturalSemiring`] delegates to these
/// operations, so any type implementing this trait can be used to count models.
pub trait SemiringItemType: std::fmt::Debug + Clone {
    /// Combines two values using the sum operation.
    fn sum(a: &Self, b: &Self) -> Self;

    /// Combines two values using the product operation.
    fn product(a: &Self, b: &Self) -> Self;

    /// Returns the identity element for the sum operation.
    fn zero() -> Self;

    /// Returns the identity element for the product operation.
    fn one() -> Self;
}

/// An integer value extended with negative and positive infinities.
///
/// This type represents the value `-∞`, a finite [`Integer`], or `+∞`. It is
/// intended to be used as the item type of a semiring, for example to count
/// models over values that may grow unboundedly or be infinite.
#[derive(Debug, Clone)]
pub enum SemiringInteger {
    /// Negative infinity.
    MinInfinity,
    /// A finite integer value.
    Integer(Integer),
    /// Positive infinity.
    MaxInfinity,
}

impl Add for &SemiringInteger {
    type Output = SemiringInteger;

    fn add(self, rhs: Self) -> Self::Output {
        match self {
            SemiringInteger::MinInfinity => match rhs {
                SemiringInteger::MinInfinity | SemiringInteger::Integer(_) => self.clone(),
                SemiringInteger::MaxInfinity => panic!(),
            },
            SemiringInteger::Integer(i0) => match rhs {
                SemiringInteger::MinInfinity | SemiringInteger::MaxInfinity => rhs.clone(),
                SemiringInteger::Integer(i1) => SemiringInteger::Integer((i0 + i1).into()),
            },
            SemiringInteger::MaxInfinity => match rhs {
                SemiringInteger::MinInfinity => panic!(),
                SemiringInteger::Integer(_) | SemiringInteger::MaxInfinity => self.clone(),
            },
        }
    }
}

impl Mul for &SemiringInteger {
    type Output = SemiringInteger;

    fn mul(self, rhs: Self) -> Self::Output {
        match self {
            SemiringInteger::MinInfinity => match rhs {
                SemiringInteger::MinInfinity | SemiringInteger::Integer(_) => self.clone(),
                SemiringInteger::MaxInfinity => panic!(),
            },
            SemiringInteger::Integer(i0) => match rhs {
                SemiringInteger::MinInfinity | SemiringInteger::MaxInfinity => rhs.clone(),
                SemiringInteger::Integer(i1) => SemiringInteger::Integer((i0 * i1).into()),
            },
            SemiringInteger::MaxInfinity => match rhs {
                SemiringInteger::MinInfinity => panic!(),
                SemiringInteger::Integer(_) | SemiringInteger::MaxInfinity => self.clone(),
            },
        }
    }
}

impl SemiringItemType for SemiringInteger {
    fn sum(a: &SemiringInteger, b: &SemiringInteger) -> SemiringInteger {
        a + b
    }

    fn product(a: &SemiringInteger, b: &SemiringInteger) -> SemiringInteger {
        a * b
    }

    fn zero() -> SemiringInteger {
        SemiringInteger::Integer(Integer::ZERO)
    }

    fn one() -> SemiringInteger {
        SemiringInteger::Integer(Integer::ONE.into())
    }
}

impl SemiringInteger {
    /// Returns the finite value stored in this [`SemiringInteger`] as an owned
    /// [`Integer`].
    ///
    /// # Panics
    ///
    /// This method panics if the value is [`MinInfinity`](Self::MinInfinity) or
    /// [`MaxInfinity`](Self::MaxInfinity).
    #[must_use]
    pub fn as_finite_integer(&self) -> Integer {
        if let Self::Integer(n) = self {
            n.into()
        } else {
            panic!()
        }
    }

    /// Returns the finite value stored in this [`SemiringInteger`] as a
    /// reference to an [`Integer`].
    ///
    /// # Panics
    ///
    /// This method panics if the value is [`MinInfinity`](Self::MinInfinity) or
    /// [`MaxInfinity`](Self::MaxInfinity).
    #[must_use]
    pub fn as_finite_integer_ref(&self) -> &Integer {
        if let Self::Integer(n) = self {
            n
        } else {
            panic!()
        }
    }
}
