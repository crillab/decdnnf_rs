use crate::{Literal, Monoid, Semiring, SemiringInteger};
use anyhow::{anyhow, Context, Result};
use rug::{Float, Integer};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Deserializer};
use serde_json::Number;
use std::num::NonZeroIsize;

/// A semiring description parsed from a JSON object.
///
/// This type is the deserialization target for a JSON representation of a
/// semiring. It records the type of the values being combined (integer or
/// float), the two [`Monoid`]s used for the sum and product operations, and an
/// optional map of per-literal weights.
///
/// The struct is normally built by [`serde_json`] from a JSON object of the
/// following shape:
///
/// ```json
/// {
///   "number_type": "integer",
///   "sum_op": "sum",
///   "product_op": "product",
///   "weights": { "1": 2, "-1": 3 }
/// }
/// ```
///
/// The `number_type` field is a string, either `"integer"` or `"float"` (case
/// insensitive). The `sum_op` and `product_op` fields are strings parsed by
/// [`Monoid::try_from`]. The `weights` field is optional and maps literals
/// (given as non-zero signed integers) to numeric weights.
#[derive(Deserialize)]
pub struct SemiringJSON {
    #[serde(deserialize_with = "deserialize_number_type")]
    number_type: SemiringItemTypeEnum,
    #[serde(deserialize_with = "deserialize_monoid")]
    sum_op: Monoid,
    #[serde(deserialize_with = "deserialize_monoid")]
    product_op: Monoid,
    weights: Option<FxHashMap<NonZeroIsize, Number>>,
}

impl SemiringJSON {
    /// Returns whether the semiring operates on integer values.
    #[must_use]
    pub fn is_integer_number_type(&self) -> bool {
        self.number_type == SemiringItemTypeEnum::Integer
    }

    /// Builds a [`Semiring`] over [`SemiringInteger`] from this description.
    ///
    /// # Panics
    ///
    /// Panics if the semiring does not operate on integers, i.e. if
    /// [`is_integer_number_type`](SemiringJSON::is_integer_number_type) is
    /// `false`.
    #[must_use]
    pub fn semiring_integer(&self) -> Semiring<SemiringInteger> {
        assert!(self.is_integer_number_type());
        Semiring::new(self.sum_op.clone(), self.product_op.clone())
    }

    /// Returns whether the semiring operates on float values.
    #[must_use]
    pub fn is_float_number_type(&self) -> bool {
        self.number_type == SemiringItemTypeEnum::Float
    }

    /// Builds a [`Semiring`] over [`Float`] from this description.
    ///
    /// # Panics
    ///
    /// Panics if the semiring does not operate on floats, i.e. if
    /// [`is_float_number_type`](SemiringJSON::is_float_number_type) is `false`.
    #[must_use]
    pub fn semiring_float(&self) -> Semiring<Float> {
        assert!(self.is_float_number_type());
        Semiring::new(self.sum_op.clone(), self.product_op.clone())
    }

    /// Returns the per-literal weights as integer values.
    ///
    /// Returns `Ok(None)` if no weights were provided. Returns an error if a
    /// weight cannot be interpreted as an integer (for example a float such as
    /// `1.5`).
    ///
    /// # Errors
    ///
    /// An error is returned if a weight is not a non-negative integer.
    pub fn weights_integer(&self) -> Result<Option<FxHashMap<Literal, SemiringInteger>>> {
        if let Some(w) = &self.weights {
            Some(w)
                .map(|m| {
                    m.iter()
                        .map(|(k, v)| {
                            if v.is_u64() {
                                Ok((
                                    Literal::from(k.get()),
                                    #[allow(clippy::missing_panics_doc)]
                                    SemiringInteger::from(Integer::from(v.as_u64().unwrap())),
                                ))
                            } else {
                                Err(anyhow!("cannot interprete number {v} as an integer"))
                            }
                        })
                        .collect::<Result<FxHashMap<_, _>>>()
                })
                .transpose()
        } else {
            Ok(None)
        }
    }

    /// Returns the per-literal weights as integer values.
    ///
    /// Returns `Ok(None)` if no weights were provided. Returns an error if a
    /// weight cannot be interpreted as an integer (for example a float such as
    /// `1.5`).
    ///
    /// # Errors
    ///
    /// An error is returned if a weight is not a non-negative integer.
    pub fn weights_float(&self) -> Result<Option<FxHashMap<Literal, Float>>> {
        if let Some(w) = &self.weights {
            Some(w)
                .map(|m| {
                    m.iter()
                        .map(|(k, v)| {
                            Float::parse(v.to_string())
                                .map(|f| {
                                    (
                                        Literal::from(k.get()),
                                        Float::with_val(crate::core::semiring::FLOAT_PRECISION, f),
                                    )
                                })
                                .with_context(|| "cannot interpretint number {v} as a float")
                        })
                        .collect::<Result<FxHashMap<_, _>>>()
                })
                .transpose()
        } else {
            Ok(None)
        }
    }
}

/// The type of the values a [`SemiringJSON`] operates on.
#[derive(PartialEq, Eq)]
pub enum SemiringItemTypeEnum {
    /// Integer values, backed by [`SemiringInteger`].
    Integer,
    /// Float values, backed by [`Float`].
    Float,
}

/// Deserializes a [`SemiringItemTypeEnum`] from a string.
///
/// Accepts `"integer"` and `"float"`, compared case-insensitively.
fn deserialize_number_type<'de, D>(deserializer: D) -> Result<SemiringItemTypeEnum, D::Error>
where
    D: Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    match s.to_lowercase().as_str() {
        "integer" => Ok(SemiringItemTypeEnum::Integer),
        "float" => Ok(SemiringItemTypeEnum::Float),
        _ => Err(serde::de::Error::custom(format!(
            r#"unknown number_type "{s}""#
        ))),
    }
}

/// Deserializes a [`Monoid`] from a string.
///
/// Delegates to [`Monoid::try_from`] and reports a deserialization error for
/// unrecognised operators.
fn deserialize_monoid<'de, D>(deserializer: D) -> Result<Monoid, D::Error>
where
    D: Deserializer<'de>,
{
    let s = String::deserialize(deserializer)?;
    if let Ok(m) = Monoid::try_from(s.as_str()) {
        Ok(m)
    } else {
        Err(serde::de::Error::custom(format!(
            r#"unknown operator "{s}""#
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(json: serde_json::Value) -> SemiringJSON {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn parse_integer_semiring() {
        let s = parse(json!({
            "number_type": "integer",
            "sum_op": "sum",
            "product_op": "product",
        }));
        assert!(s.is_integer_number_type());
        assert!(!s.is_float_number_type());
        assert!(s.weights_integer().unwrap().is_none());
    }

    #[test]
    fn parse_float_semiring_case_insensitive() {
        let s = parse(json!({
            "number_type": "FLOAT",
            "sum_op": "max",
            "product_op": "sum",
        }));
        assert!(s.is_float_number_type());
        assert!(!s.is_integer_number_type());
    }

    #[test]
    fn semiring_integer_uses_given_monoids() {
        let s = parse(json!({
            "number_type": "integer",
            "sum_op": "sum",
            "product_op": "product",
        }));
        let sr = s.semiring_integer();
        let a = SemiringInteger::from(Integer::from(2));
        let b = SemiringInteger::from(Integer::from(3));
        assert_eq!(sr.sum(&a, &b), SemiringInteger::from(Integer::from(5)));
        assert_eq!(sr.product(&a, &b), SemiringInteger::from(Integer::from(6)));
    }

    #[test]
    fn semiring_float_uses_given_monoids() {
        let s = parse(json!({
            "number_type": "float",
            "sum_op": "sum",
            "product_op": "max",
        }));
        let sr = s.semiring_float();
        let a = Float::with_val(53, 2.5);
        let b = Float::with_val(53, 4.0);
        assert_eq!(sr.sum(&a, &b), Float::with_val(53, 6.5));
        assert_eq!(sr.product(&a, &b), Float::with_val(53, 4.0));
    }

    #[test]
    fn weights_integer_parses_positive_and_negative() {
        let s = parse(json!({
            "number_type": "integer",
            "sum_op": "sum",
            "product_op": "product",
            "weights": { "1": 2, "-1": 3 }
        }));
        let w = s.weights_integer().unwrap().unwrap();
        assert_eq!(
            w.get(&Literal::from(1)),
            Some(&SemiringInteger::from(Integer::from(2)))
        );
        assert_eq!(
            w.get(&Literal::from(-1)),
            Some(&SemiringInteger::from(Integer::from(3)))
        );
        assert_eq!(w.len(), 2);
    }

    #[test]
    fn weights_integer_rejects_non_integer_value() {
        let s = parse(json!({
            "number_type": "integer",
            "sum_op": "sum",
            "product_op": "product",
            "weights": { "1": 1.5 }
        }));
        assert!(s.weights_integer().is_err());
    }

    #[test]
    fn semiring_integer_panics_on_float_type() {
        let s = parse(json!({
            "number_type": "float",
            "sum_op": "sum",
            "product_op": "product",
        }));
        assert!(std::panic::catch_unwind(|| s.semiring_integer()).is_err());
    }

    #[test]
    fn semiring_float_panics_on_integer_type() {
        let s = parse(json!({
            "number_type": "integer",
            "sum_op": "sum",
            "product_op": "product",
        }));
        assert!(std::panic::catch_unwind(|| s.semiring_float()).is_err());
    }

    #[test]
    fn rejects_unknown_number_type() {
        let err = serde_json::from_value::<SemiringJSON>(json!({
            "number_type": "bogus",
            "sum_op": "sum",
            "product_op": "product",
        }));
        assert!(err.is_err());
    }

    #[test]
    fn rejects_unknown_operator() {
        let err = serde_json::from_value::<SemiringJSON>(json!({
            "number_type": "integer",
            "sum_op": "bogus",
            "product_op": "product",
        }));
        assert!(err.is_err());
    }

    #[test]
    fn monoid_try_from_matches_deserializer() {
        let s = parse(json!({
            "number_type": "integer",
            "sum_op": "+",
            "product_op": "*",
        }));
        let sr = s.semiring_integer();
        let a = SemiringInteger::from(Integer::from(10));
        let b = SemiringInteger::from(Integer::from(4));
        assert_eq!(sr.sum(&a, &b), SemiringInteger::from(Integer::from(14)));
        assert_eq!(sr.product(&a, &b), SemiringInteger::from(Integer::from(40)));
    }

    #[test]
    fn nonzero_key_is_required() {
        let err = serde_json::from_value::<SemiringJSON>(json!({
            "number_type": "integer",
            "sum_op": "sum",
            "product_op": "product",
            "weights": { "0": 1 }
        }));
        assert!(err.is_err());
    }
}
