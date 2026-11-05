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
//! positive infinities, which can be used with a semiring such as the one
//! built by [`counting_semiring`].

use anyhow::{anyhow, Context, Result};
use rug::{float::Special, Float, Integer};
use std::{
    fmt::{Debug, Display},
    ops::{Add, Mul},
};

/// An algebraic structure providing the operations needed to evaluate a
/// decision-DNNF.
///
/// The struct abstracts over two binary operations, together with their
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
pub struct Semiring<T>
where
    T: SemiringItemType,
{
    sum: Monoid<T>,
    product: Monoid<T>,
}

impl<T> Semiring<T>
where
    T: SemiringItemType,
{
    /// Creates a new semiring given its two monoids.
    #[must_use]
    pub fn new(sum: Monoid<T>, product: Monoid<T>) -> Self {
        Self { sum, product }
    }

    /// Combines two values using the sum operation.
    pub fn sum(&self, a: &T, b: &T) -> T {
        self.sum.op(a, b)
    }

    /// Returns the identity element for [`sum`](Semiring::sum).
    #[must_use]
    pub fn sum_identity(&self) -> &T {
        self.sum.neutral()
    }

    /// Returns `true` iff the passed element is the identity element for [`sum`](Semiring::sum).
    pub fn is_sum_identity(&self, t: &T) -> bool {
        self.sum.is_neutral(t)
    }

    /// Combines two values using the product operation.
    pub fn product(&self, a: &T, b: &T) -> T {
        self.product.op(a, b)
    }

    /// Returns the identity element for [`product`](Semiring::product).
    #[must_use]
    pub fn product_identity(&self) -> &T {
        self.product.neutral()
    }

    /// A partial check of the expected properties of a semiring.
    /// In case no error is returned, it is not proved the semiring is correct.
    ///
    /// # Errors
    ///
    /// An error is returned if a semiring property is proved to be violated.
    pub fn check_semiring(&self) -> Result<()> {
        let ctx = "while checking the semiring";
        check_monoid::<T>(&self.sum)
            .context("while checking the sum monoid")
            .context(ctx)?;
        let one = T::one();
        let two = T::sum(&one, &one);
        let three = T::sum(&two, &one);
        let four = T::sum(&three, &one);
        if !T::approx_eq(&self.sum(&three, &four), &self.sum(&four, &three)) {
            return Err(anyhow!("sum monoid is not commutative")).context(ctx);
        }
        check_monoid::<T>(&self.product)
            .context("while checking the product monoid")
            .context(ctx)?;
        if !T::approx_eq(
            &self.product(&two, &self.sum(&three, &four)),
            &self.sum(&self.product(&two, &three), &self.product(&two, &four)),
        ) {
            return Err(anyhow!("product is not distributive over sum (left)")).context(ctx);
        }
        if !T::approx_eq(
            &self.product(&self.sum(&two, &three), &four),
            &self.sum(&self.product(&two, &four), &self.product(&three, &four)),
        ) {
            return Err(anyhow!("product is not distributive over sum (right)")).context(ctx);
        }
        if !T::approx_eq(
            &self.product(&three, self.sum_identity()),
            self.sum_identity(),
        ) {
            return Err(anyhow!("sum neutral does not annihilate product (right)")).context(ctx);
        }

        if !T::approx_eq(
            &self.product(self.sum_identity(), &three),
            self.sum_identity(),
        ) {
            return Err(anyhow!("sum neutral does not annihilate product (left)")).context(ctx);
        }
        Ok(())
    }
}

fn check_monoid<T>(monoid: &Monoid<T>) -> Result<()>
where
    T: SemiringItemType,
{
    let ctx = "while checking the monoid";
    let one = T::one();
    let two = T::sum(&one, &one);
    let three = T::sum(&two, &one);
    let four = T::sum(&three, &one);
    if !T::approx_eq(
        &monoid.op(&monoid.op(&two, &three), &four),
        &monoid.op(&two, &monoid.op(&three, &four)),
    ) {
        return Err(anyhow!("monoid function is not associative")).context(ctx);
    }
    if !T::approx_eq(&monoid.op(&three, monoid.neutral()), &three) {
        return Err(anyhow!("monoid neutral is incorrect")).context(ctx);
    }
    Ok(())
}

impl<T> Display for Semiring<T>
where
    T: SemiringItemType,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "({}, {}, {})",
            T::type_to_str(),
            self.sum.display(),
            self.product.display()
        )
    }
}

/// Reduces an owned iterator of values to a single value using the sum
/// operation of the given semiring.
///
/// Starts from the sum identity and folds the items left to right. Returns the
/// sum identity if the iterator is empty.
pub fn iter_sum<I, T>(semiring: &Semiring<T>, iter: I) -> T
where
    I: IntoIterator<Item = T>,
    T: SemiringItemType,
{
    let mut result = semiring.sum_identity().clone();
    for t in iter {
        result = semiring.sum(&result, &t);
    }
    result
}

/// Reduces an iterator of references to values to a single value using the sum
/// operation of the given semiring.
///
/// Behaves like [`iter_sum`] but borrows the items instead of taking ownership.
pub fn iter_sum_by_ref<'a, I, T>(semiring: &Semiring<T>, iter: I) -> T
where
    I: IntoIterator<Item = &'a T>,
    T: SemiringItemType,
    T: 'a,
{
    let mut result = semiring.sum_identity().clone();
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
pub fn iter_product<I, T>(semiring: &Semiring<T>, iter: I) -> T
where
    I: IntoIterator<Item = T>,
    T: SemiringItemType,
{
    let mut result = semiring.product_identity().clone();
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
pub fn iter_product_by_ref<'a, I, T>(semiring: &Semiring<T>, iter: I) -> T
where
    I: IntoIterator<Item = &'a T>,
    T: SemiringItemType,
    T: 'a,
{
    let mut result = semiring.product_identity().clone();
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
#[must_use]
pub fn counting_semiring<T>() -> Semiring<T>
where
    T: SemiringItemType,
{
    Semiring {
        sum: sum_monoid(),
        product: product_monoid(),
    }
}

/// The type of the binary operation held by a [`Monoid`].
pub type MonoidOpType<T> = dyn Fn(&T, &T) -> T;

/// A monoid, used to describe one of the two operations of a [`Semiring`].
///
/// A [`Semiring`] is built from a pair of monoids: one for the *sum*
/// operation and one for the *product* operation. Each monoid provides a
/// binary operation [`op`](Monoid::op) together with its identity element
/// [`neutral`](Monoid::neutral), which is used as the operation's
/// `sum_identity` or `product_identity` respectively.
///
/// The constructors [`sum_monoid`], [`product_monoid`], [`min_monoid`] and
/// [`max_monoid`] build the standard monoids over a given
/// [`SemiringItemType`]. The [`min_monoid`] and [`max_monoid`] monoids make it
/// possible to build semirings that compute quantities such as the minimum or
/// maximum weight of a model instead of counting them.
pub struct Monoid<T>
where
    T: SemiringItemType,
{
    op: Box<MonoidOpType<T>>,
    neutral: T,
    display: &'static str,
}

impl<T> Monoid<T>
where
    T: SemiringItemType,
{
    /// Creates a new monoid from its binary operation, neutral element and a
    /// textual representation of the operation.
    ///
    /// The `display` string is used by [`display`](Monoid::display) to render
    /// the monoid as `<operator>`. Consider using the constructors
    /// [`sum_monoid`], [`product_monoid`], [`min_monoid`] and [`max_monoid`]
    /// instead, which build the standard monoids with the correct neutral
    /// elements.
    #[must_use]
    pub fn new(op: Box<MonoidOpType<T>>, neutral: T, display: &'static str) -> Self {
        Self {
            op,
            neutral,
            display,
        }
    }

    /// Combines two values using this monoid's binary operation.
    pub fn op(&self, a: &T, b: &T) -> T {
        (self.op)(a, b)
    }

    /// Returns the identity element of this monoid's binary operation.
    #[must_use]
    pub fn neutral(&self) -> &T {
        &self.neutral
    }

    /// Returns `true` iff the passed element is the identity element of this
    /// monoid's binary operation.
    #[must_use]
    pub fn is_neutral(&self, t: &T) -> bool {
        &self.neutral == t
    }

    /// Returns a textual representation of this monoid, in the form
    /// `(<operator>, <neutral>)`.
    #[must_use]
    pub fn display(&self) -> String {
        format!("({}, {})", self.display, self.neutral())
    }
}

/// Builds the monoid whose binary operation is addition and whose neutral
/// element is `T::zero()`.
#[must_use]
pub fn sum_monoid<T>() -> Monoid<T>
where
    T: SemiringItemType,
{
    Monoid {
        op: Box::new(|a, b| T::sum(a, b)),
        neutral: T::zero(),
        display: "+",
    }
}

/// Builds the monoid whose binary operation is multiplication and whose
/// neutral element is `T::one()`.
#[must_use]
pub fn product_monoid<T>() -> Monoid<T>
where
    T: SemiringItemType,
{
    Monoid {
        op: Box::new(|a, b| T::product(a, b)),
        neutral: T::one(),
        display: "*",
    }
}

/// Builds the monoid whose binary operation takes the minimum of two values
/// and whose neutral element is `T::plus_infinity()`.
#[must_use]
pub fn min_monoid<T>() -> Monoid<T>
where
    T: SemiringItemType,
{
    Monoid {
        op: Box::new(|a, b| T::min(a, b)),
        neutral: T::plus_infinity(),
        display: "min",
    }
}

/// Builds the monoid whose binary operation takes the maximum of two values
/// and whose neutral element is `T::minus_infinity()`.
#[must_use]
pub fn max_monoid<T>() -> Monoid<T>
where
    T: SemiringItemType,
{
    Monoid {
        op: Box::new(|a, b| T::max(a, b)),
        neutral: T::minus_infinity(),
        display: "max",
    }
}

/// The operations that the item type of a [`Semiring`] must support.
///
/// An item type provides the two binary operations (sum and product) together
/// with their identity elements. The [`counting_semiring`] delegates to these
/// operations, so any type implementing this trait can be used to count models.
pub trait SemiringItemType: Debug + Clone + Display + PartialEq {
    /// Combines two values using the sum operation.
    fn sum(a: &Self, b: &Self) -> Self;

    /// Combines two values using the product operation.
    fn product(a: &Self, b: &Self) -> Self;

    /// Combines two values using the max operation.
    fn max(a: &Self, b: &Self) -> Self;

    /// Combines two values using the min operation.
    fn min(a: &Self, b: &Self) -> Self;

    /// Returns the value zero.
    fn zero() -> Self;

    /// Returns the value one.
    fn one() -> Self;

    /// Returns the value +infinity.
    fn plus_infinity() -> Self;

    /// Returns the value -infinity.
    fn minus_infinity() -> Self;

    /// Returns `true` iff the value is zero.
    fn is_zero(&self) -> bool {
        self == &Self::zero()
    }

    /// Returns `true` iff the value is one.
    fn is_one(&self) -> bool {
        self == &Self::one()
    }

    /// Returns `true` iff the value is +infinity.
    fn is_plus_infinity(&self) -> bool {
        self == &Self::plus_infinity()
    }

    /// Returns `true` iff the value is -infinity.
    fn is_minus_infinity(&self) -> bool {
        self == &Self::minus_infinity()
    }

    /// Returns a textual representation of the underlying type.
    fn type_to_str() -> &'static str;

    /// The equality used by [`Semiring::check_semiring`]. Types whose operations
    /// round their results should tolerate these rounding errors.
    fn approx_eq(a: &Self, b: &Self) -> bool {
        a == b
    }
}

/// An integer value extended with negative and positive infinities.
///
/// This type represents the value `-∞`, a finite [`Integer`], or `+∞`. It is
/// intended to be used as the item type of a semiring, for example to count
/// models over values that may grow unboundedly or be infinite.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SemiringInteger {
    /// Negative infinity.
    MinusInfinity,
    /// A finite integer value.
    Integer(Integer),
    /// Positive infinity.
    PlusInfinity,
}

impl From<Integer> for SemiringInteger {
    fn from(value: Integer) -> Self {
        Self::Integer(value)
    }
}

impl Add for &SemiringInteger {
    type Output = SemiringInteger;

    fn add(self, rhs: Self) -> Self::Output {
        match self {
            SemiringInteger::MinusInfinity => match rhs {
                SemiringInteger::MinusInfinity | SemiringInteger::Integer(_) => self.clone(),
                SemiringInteger::PlusInfinity => panic!(),
            },
            SemiringInteger::Integer(i0) => match rhs {
                SemiringInteger::MinusInfinity | SemiringInteger::PlusInfinity => rhs.clone(),
                SemiringInteger::Integer(i1) => SemiringInteger::Integer((i0 + i1).into()),
            },
            SemiringInteger::PlusInfinity => match rhs {
                SemiringInteger::MinusInfinity => panic!(),
                SemiringInteger::Integer(_) | SemiringInteger::PlusInfinity => self.clone(),
            },
        }
    }
}

impl Mul for &SemiringInteger {
    type Output = SemiringInteger;

    fn mul(self, rhs: Self) -> Self::Output {
        match self {
            SemiringInteger::MinusInfinity => match rhs {
                SemiringInteger::MinusInfinity | SemiringInteger::Integer(_) => self.clone(),
                SemiringInteger::PlusInfinity => panic!(),
            },
            SemiringInteger::Integer(i0) => match rhs {
                SemiringInteger::MinusInfinity | SemiringInteger::PlusInfinity => rhs.clone(),
                SemiringInteger::Integer(i1) => SemiringInteger::Integer((i0 * i1).into()),
            },
            SemiringInteger::PlusInfinity => match rhs {
                SemiringInteger::MinusInfinity => panic!(),
                SemiringInteger::Integer(_) | SemiringInteger::PlusInfinity => self.clone(),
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

    fn max(a: &Self, b: &Self) -> Self {
        Ord::max(a, b).clone()
    }

    fn min(a: &Self, b: &Self) -> Self {
        Ord::min(a, b).clone()
    }

    fn zero() -> SemiringInteger {
        SemiringInteger::Integer(Integer::ZERO)
    }

    fn one() -> SemiringInteger {
        SemiringInteger::Integer(Integer::ONE.into())
    }

    fn plus_infinity() -> Self {
        Self::PlusInfinity
    }

    fn minus_infinity() -> Self {
        Self::MinusInfinity
    }

    fn type_to_str() -> &'static str {
        "integer"
    }
}

impl Display for SemiringInteger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SemiringInteger::MinusInfinity => write!(f, "-infinity"),
            SemiringInteger::Integer(integer) => write!(f, "{integer}"),
            SemiringInteger::PlusInfinity => write!(f, "+infinity"),
        }
    }
}

impl SemiringInteger {
    /// Returns the finite value stored in this [`SemiringInteger`] as an owned
    /// [`Integer`].
    ///
    /// # Panics
    ///
    /// This method panics if the value is [`MinusInfinity`](Self::MinusInfinity) or
    /// [`PlusInfinity`](Self::PlusInfinity).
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
    /// This method panics if the value is [`MinusInfinity`](Self::MinusInfinity) or
    /// [`PlusInfinity`](Self::PlusInfinity).
    #[must_use]
    pub fn as_finite_integer_ref(&self) -> &Integer {
        if let Self::Integer(n) = self {
            n
        } else {
            panic!()
        }
    }
}

/// The precision for floats.
/// See [`Float::with_val`].
pub const FLOAT_PRECISION: u32 = 53;

impl SemiringItemType for Float {
    fn sum(a: &Self, b: &Self) -> Self {
        Float::with_val(FLOAT_PRECISION, a + b)
    }

    fn product(a: &Self, b: &Self) -> Self {
        if a.is_infinite() {
            a.clone()
        } else if b.is_infinite() {
            b.clone()
        } else {
            Float::with_val(FLOAT_PRECISION, a * b)
        }
    }

    fn max(a: &Self, b: &Self) -> Self {
        if a > b {
            a.clone()
        } else {
            b.clone()
        }
    }

    fn min(a: &Self, b: &Self) -> Self {
        if a < b {
            a.clone()
        } else {
            b.clone()
        }
    }

    fn zero() -> Self {
        Float::with_val(FLOAT_PRECISION, Special::Zero)
    }

    fn one() -> Self {
        Float::with_val(FLOAT_PRECISION, 1)
    }

    fn plus_infinity() -> Self {
        Float::with_val(FLOAT_PRECISION, Special::Infinity)
    }

    fn minus_infinity() -> Self {
        Float::with_val(FLOAT_PRECISION, Special::NegInfinity)
    }

    fn type_to_str() -> &'static str {
        "float"
    }

    fn approx_eq(a: &Self, b: &Self) -> bool {
        if a == b {
            return true;
        }
        let (x, y) = (a.to_f64(), b.to_f64());
        x.is_finite() && y.is_finite() && (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rug::Integer;

    fn semiring_int(n: i32) -> SemiringInteger {
        SemiringInteger::Integer(Integer::from(n))
    }

    #[test]
    fn natural_sum_and_product() {
        let s = counting_semiring();
        assert_eq!(s.sum(&semiring_int(2), &semiring_int(3)), semiring_int(5));
        assert_eq!(
            s.product(&semiring_int(2), &semiring_int(3)),
            semiring_int(6)
        );
    }

    #[test]
    fn natural_identities() {
        let s = counting_semiring::<SemiringInteger>();
        let id: SemiringInteger = s.sum_identity().clone();
        assert_eq!(id, SemiringInteger::zero());
        let one: SemiringInteger = s.product_identity().clone();
        assert_eq!(one, SemiringInteger::one());
        assert_eq!(s.sum(&semiring_int(7), s.sum_identity()), semiring_int(7));
        assert_eq!(
            s.product(&semiring_int(7), s.product_identity()),
            semiring_int(7)
        );
    }

    #[test]
    fn iter_sum_accumulates() {
        let s = counting_semiring();
        let items = [semiring_int(1), semiring_int(2), semiring_int(3)];
        assert_eq!(iter_sum(&s, items.iter().cloned()), semiring_int(6));
    }

    #[test]
    fn iter_sum_empty_is_identity() {
        let s = counting_semiring();
        let items: Vec<SemiringInteger> = Vec::new();
        assert_eq!(iter_sum(&s, items), s.sum_identity().clone());
    }

    #[test]
    fn iter_sum_by_ref_borrows() {
        let s = counting_semiring();
        let items = [semiring_int(4), semiring_int(5)];
        assert_eq!(iter_sum_by_ref(&s, items.iter()), semiring_int(9));
    }

    #[test]
    fn iter_product_accumulates() {
        let s = counting_semiring();
        let items = [semiring_int(2), semiring_int(3), semiring_int(4)];
        assert_eq!(iter_product(&s, items.iter().cloned()), semiring_int(24));
    }

    #[test]
    fn iter_product_empty_is_identity() {
        let s = counting_semiring();
        let items: Vec<SemiringInteger> = Vec::new();
        assert_eq!(iter_product(&s, items), s.product_identity().clone());
    }

    #[test]
    fn iter_product_by_ref_borrows() {
        let s = counting_semiring();
        let items = [semiring_int(6), semiring_int(7)];
        assert_eq!(iter_product_by_ref(&s, items.iter()), semiring_int(42));
    }

    #[test]
    fn semiring_integer_finite_addition() {
        assert_eq!(&semiring_int(2) + &semiring_int(3), semiring_int(5));
        assert_eq!(&semiring_int(-2) + &semiring_int(5), semiring_int(3));
    }

    #[test]
    fn semiring_integer_finite_multiplication() {
        assert_eq!(&semiring_int(6) * &semiring_int(7), semiring_int(42));
        assert_eq!(&semiring_int(-3) * &semiring_int(4), semiring_int(-12));
    }

    #[test]
    fn semiring_integer_infinity_arithmetic() {
        let pos = SemiringInteger::PlusInfinity;
        let neg = SemiringInteger::MinusInfinity;
        assert_eq!(&pos + &semiring_int(5), pos);
        assert_eq!(&semiring_int(5) + &neg, neg);
        assert_eq!(&pos * &semiring_int(2), pos);
        assert_eq!(&semiring_int(2) * &neg, neg);
        assert_eq!(&pos + &pos, pos);
        assert_eq!(&neg * &neg, neg);
    }

    #[test]
    fn semiring_integer_min_max() {
        assert_eq!(
            SemiringItemType::max(&semiring_int(1), &semiring_int(2)),
            semiring_int(2)
        );
        assert_eq!(
            SemiringItemType::min(&semiring_int(1), &semiring_int(2)),
            semiring_int(1)
        );
        assert_eq!(
            SemiringItemType::max(&SemiringInteger::MinusInfinity, &semiring_int(0)),
            semiring_int(0)
        );
        assert_eq!(
            SemiringItemType::min(&semiring_int(0), &SemiringInteger::PlusInfinity),
            semiring_int(0)
        );
    }

    #[test]
    fn semiring_integer_identities() {
        assert_eq!(SemiringInteger::zero(), semiring_int(0));
        assert_eq!(SemiringInteger::one(), semiring_int(1));
        assert_eq!(
            SemiringInteger::plus_infinity(),
            SemiringInteger::PlusInfinity
        );
        assert_eq!(
            SemiringInteger::minus_infinity(),
            SemiringInteger::MinusInfinity
        );
    }

    #[test]
    fn as_finite_integer_extracts_value() {
        assert_eq!(semiring_int(123).as_finite_integer(), Integer::from(123));
        assert_eq!(
            semiring_int(123).as_finite_integer_ref(),
            &Integer::from(123)
        );
    }

    #[test]
    fn float_semiring_basics() {
        let s = counting_semiring();
        let a = Float::with_val(FLOAT_PRECISION, 2.5);
        let b = Float::with_val(FLOAT_PRECISION, 4.0);
        assert_eq!(s.sum(&a, &b), Float::with_val(FLOAT_PRECISION, 6.5));
        assert_eq!(s.product(&a, &b), Float::with_val(FLOAT_PRECISION, 10.0));
    }

    #[test]
    fn float_semiring_identities() {
        let s = counting_semiring::<Float>();
        let id: Float = s.sum_identity().clone();
        assert_eq!(id, Float::zero());
        let one: Float = s.product_identity().clone();
        assert_eq!(one, Float::one());
        assert_eq!(
            Float::plus_infinity(),
            Float::with_val(FLOAT_PRECISION, Special::Infinity)
        );
        assert_eq!(
            Float::minus_infinity(),
            Float::with_val(FLOAT_PRECISION, Special::NegInfinity)
        );
    }

    #[test]
    fn test_is_semiring() {
        assert!(counting_semiring::<SemiringInteger>()
            .check_semiring()
            .is_ok());
        assert!(counting_semiring::<Float>().check_semiring().is_ok());
        assert!(Semiring::<SemiringInteger>::new(sum_monoid(), sum_monoid())
            .check_semiring()
            .is_err());
    }

    #[test]
    fn test_check_rejects_product_as_sum() {
        fn non_semirings<T: SemiringItemType>() -> Vec<Semiring<T>> {
            vec![
                Semiring::new(product_monoid(), product_monoid()),
                Semiring::new(product_monoid(), min_monoid()),
                Semiring::new(product_monoid(), max_monoid()),
            ]
        }
        for s in non_semirings::<SemiringInteger>() {
            assert!(s.check_semiring().is_err(), "{s}");
        }
        for s in non_semirings::<Float>() {
            assert!(s.check_semiring().is_err(), "{s}");
        }
    }

    #[test]
    fn test_check_accepts_log_semirings() {
        for base in [std::f64::consts::E, 10.0, 2.0, 3.0, 1.5, 7.0] {
            let op = move |a: &Float, b: &Float| {
                let (hi, lo) = if a > b { (a, b) } else { (b, a) };
                if lo.is_infinite() {
                    return hi.clone();
                }
                let ln_base = Float::with_val(FLOAT_PRECISION, base).ln();
                let gap = Float::with_val(FLOAT_PRECISION, lo - hi) * &ln_base;
                hi + gap.exp().ln_1p() / &ln_base
            };
            let log_sum = Monoid::new(Box::new(op), Float::minus_infinity(), "log-sum");
            let s = Semiring::new(log_sum, sum_monoid());
            assert!(s.check_semiring().is_ok(), "base {base}");
        }
    }
}
