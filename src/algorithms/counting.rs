use crate::{
    core::{EdgeIndex, Node, NodeIndex},
    semiring::{self, SemiringItemType},
    Assumptions, DecisionDNNF, Literal, Semiring,
};
use anyhow::{anyhow, Result};
use std::{rc::Rc, sync::OnceLock};

/// A structure used to count the models of a [`DecisionDNNF`].
///
/// The algorithm runs in time polynomial in the size of the Decision-DNNF.
///
/// # Example
///
/// ```
/// use decdnnf_rs::{DecisionDNNF, DecisionDNNFReader, ModelCounter, SemiringInteger};
///
/// fn count_models(ddnnf: &DecisionDNNF) {
///     let model_counter = ModelCounter::<SemiringInteger>::new(ddnnf, false);
///     println!("the formula has {} models", model_counter.global_count().as_finite_integer());
/// }
/// # count_models(&decdnnf_rs::D4Reader::default().read("t 1 0".as_bytes()).unwrap())
/// ```
pub struct ModelCounter<'a, T>
where
    T: SemiringItemType,
{
    ddnnf: &'a DecisionDNNF,
    assumptions: Option<Rc<Assumptions>>,
    n_models: OnceLock<Vec<Option<T>>>,
    partial_models: bool,
    weights: Vec<Option<T>>,
    semiring: Semiring<T>,
}

impl<'a, T> ModelCounter<'a, T>
where
    T: SemiringItemType,
{
    /// Builds a new model counter given a formula.
    ///
    /// This function can both count the number of full models (the number of interpretations that satisfy the formula)
    /// or partial models (the number of model graphs; see the research paper *[Leveraging Decision-DNNF Compilation for Enumerating Disjoint Partial Models](https://doi.org/10.24963/kr.2024/48))*.
    ///
    /// Creating a [`ModelCounter`] does not count the models. They are counted when needed.
    #[must_use]
    pub fn new(ddnnf: &'a DecisionDNNF, partial_models: bool) -> Self {
        Self {
            ddnnf,
            assumptions: None,
            n_models: OnceLock::new(),
            partial_models,
            weights: vec![None; ddnnf.n_vars() << 1],
            semiring: semiring::counting_semiring(),
        }
    }

    /// Set assumption literals, reducing the number of models.
    ///
    /// The only models to be considered are those that contain all the literals marked as assumptions.
    ///
    /// If the number of models was counted before calling this method, it is cleared.
    pub fn set_assumptions(&mut self, assumptions: Rc<Assumptions>) {
        self.assumptions = Some(assumptions);
        self.n_models.take();
    }

    /// Returns the assumptions set by the [`set_assumptions`](Self::set_assumptions) method.
    ///
    /// The assumptions are returned as an [`Option`] indicating whether assumptions have been set.
    pub fn assumptions(&self) -> Option<Rc<Assumptions>> {
        self.assumptions.as_ref().map(Rc::clone)
    }

    /// Sets the semiring used to compute the number of models.
    ///
    /// By default, the [`counting_semiring`](semiring::counting_semiring) is
    /// used. A different semiring can be provided to compute other quantities
    /// over the decision-DNNF.
    ///
    /// # Errors
    ///
    /// This method returns an error if the counter was created to count partial
    /// models, in which case the semiring cannot be changed.
    pub fn set_semiring(&mut self, semiring: Semiring<T>) -> Result<()> {
        if self.partial_models {
            return Err(anyhow!(
                "cannot change the semiring when counting partial models"
            ));
        }
        self.semiring = semiring;
        self.n_models.take();
        Ok(())
    }

    /// Sets the weights of the literals.
    ///
    /// The weights are given as a vector indexed by the internal representation
    /// of the literals, whose length must be twice the number of variables.
    /// Each entry is an optional weight; a `None` weight falls back to the
    /// product identity of the semiring.
    ///
    /// # Errors
    ///
    /// This method returns an error if the counter was created to count partial
    /// models, in which case weights cannot be set.
    pub fn set_weights(&mut self, weights: Vec<Option<T>>) -> Result<()> {
        if self.partial_models {
            return Err(anyhow!(
                "cannot change set weights when counting partial models"
            ));
        }
        self.weights = weights;
        self.n_models.take();
        Ok(())
    }

    fn get_or_compute_n_models(&self) -> &[Option<T>] {
        self.n_models.get_or_init(|| {
            let (root_free_vars_weight, or_children_free_vars_weights) = self.free_vars_params();
            let mut n_models = vec![None; self.ddnnf.nodes().as_slice().len()];
            self.compute_models_from(
                &root_free_vars_weight,
                &or_children_free_vars_weights,
                NodeIndex::from(0),
                &mut n_models,
            );
            n_models
        })
    }

    fn free_vars_params(&self) -> (T, Vec<Vec<T>>) {
        if self.partial_models {
            (
                T::one(),
                self.ddnnf
                    .nodes()
                    .as_slice()
                    .iter()
                    .map(|n| {
                        if let Node::Or(children) = n {
                            vec![T::one(); children.len()]
                        } else {
                            vec![]
                        }
                    })
                    .collect::<Vec<_>>(),
            )
        } else {
            let free_variables = self.ddnnf.free_vars();
            let product_identity = self.semiring.product_identity();
            let free_vars_weight = |lits: &[Literal]| {
                semiring::iter_product(
                    &self.semiring,
                    lits.iter().map(|l| {
                        match self.assumptions.as_ref().and_then(|a| a[l.var_index()]) {
                            Some(b) if b == l.polarity() => self.weights[l.into_usize()]
                                .as_ref()
                                .unwrap_or(product_identity)
                                .clone(),
                            Some(_) => self.weights[l.flip().into_usize()]
                                .as_ref()
                                .unwrap_or(product_identity)
                                .clone(),
                            None => self.semiring.sum(
                                self.weights[l.into_usize()]
                                    .as_ref()
                                    .unwrap_or(product_identity),
                                self.weights[l.flip().into_usize()]
                                    .as_ref()
                                    .unwrap_or(product_identity),
                            ),
                        }
                    }),
                )
            };
            (
                free_vars_weight(free_variables.root_free_vars()),
                (0..self.ddnnf.n_nodes())
                    .map(|i| {
                        free_variables
                            .or_free_vars()
                            .iter_child_free_vars(i)
                            .map(&free_vars_weight)
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>(),
            )
        }
    }

    fn compute_models_from(
        &self,
        root_free_vars_weight: &T,
        or_children_free_vars_weights: &[Vec<T>],
        index: NodeIndex,
        n_models: &mut [Option<T>],
    ) where
        T: SemiringItemType,
    {
        if n_models[usize::from(index)].is_some() {
            return;
        }
        let edge_indices = match &self.ddnnf.nodes()[index] {
            Node::And(edge_indices) | Node::Or(edge_indices) => edge_indices.clone(),
            Node::True | Node::False => vec![],
        };
        let in_contradiction_with_assumptions = |e: EdgeIndex| {
            if let Some(assumps) = &self.assumptions {
                self.ddnnf.edges()[e]
                    .propagated()
                    .iter()
                    .any(|l| assumps[l.var_index()].is_some_and(|p| p != l.polarity()))
            } else {
                false
            }
        };
        for e in edge_indices {
            if in_contradiction_with_assumptions(e) {
                continue;
            }
            let target = self.ddnnf.edges()[e].target();
            self.compute_models_from(
                root_free_vars_weight,
                or_children_free_vars_weights,
                target,
                n_models,
            );
        }
        let sum_identity = self.semiring.sum_identity();
        let iter_for_children = |c: &'a Vec<EdgeIndex>| {
            c.iter().map(|e| -> T {
                if in_contradiction_with_assumptions(*e) {
                    return sum_identity.clone();
                }
                let propagations_weight = semiring::iter_product_by_ref(
                    &self.semiring,
                    self.ddnnf.edges()[*e]
                        .propagated()
                        .iter()
                        .filter_map(|w| self.weights[w.into_usize()].as_ref()),
                );
                self.semiring.product(
                    n_models[usize::from(self.ddnnf.edges()[*e].target())]
                        .as_ref()
                        .unwrap(),
                    &propagations_weight,
                )
            })
        };
        let mut n = match &self.ddnnf.nodes()[index] {
            Node::And(edge_indices) => {
                semiring::iter_product(&self.semiring, iter_for_children(edge_indices))
            }
            Node::Or(edge_indices) => semiring::iter_sum(
                &self.semiring,
                iter_for_children(edge_indices)
                    .zip(or_children_free_vars_weights[usize::from(index)].iter())
                    .map(|(n, w)| self.semiring.product(&n, w)),
            ),
            Node::True => self.semiring.product_identity().clone(),
            Node::False => self.semiring.sum_identity().clone(),
        };
        if index == NodeIndex::from(0) {
            n = self.semiring.product(&n, root_free_vars_weight);
        }
        n_models[usize::from(index)] = Some(n);
    }

    /// Returns the number of elements counted in the entire formula.
    #[must_use]
    #[allow(clippy::missing_panics_doc)]
    pub fn global_count(&self) -> &T {
        self.get_or_compute_n_models()[0].as_ref().unwrap()
    }

    /// Returns the underlying the [`DecisionDNNF`].
    #[must_use]
    pub fn ddnnf(&self) -> &DecisionDNNF {
        self.ddnnf
    }

    /// Returns the number of elements counted in the subformula rooted at the given node index.
    ///
    /// # Panics
    ///
    /// This function panics if the provided node index is greater than or equal to the number of nodes in the formula.
    #[must_use]
    pub fn count_from(&self, index: NodeIndex) -> &T {
        self.get_or_compute_n_models()[usize::from(index)]
            .as_ref()
            .unwrap()
    }

    /// Returns a Boolean value indicating whether partial models are computed (`false` is returns in case full models are computed).
    #[must_use]
    pub fn partial_models(&self) -> bool {
        self.partial_models
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{semiring, D4Reader, DecisionDNNFReader, SemiringInteger};
    use rug::{Float, Integer};

    fn assert_counts(
        instance: &str,
        n_vars: Option<usize>,
        expected_model_count: usize,
        expected_path_count: usize,
    ) {
        assert_counts_under_assumptions(
            instance,
            n_vars,
            expected_model_count,
            expected_path_count,
            None,
        );
    }

    fn assert_counts_under_assumptions(
        instance: &str,
        n_vars: Option<usize>,
        expected_model_count: usize,
        expected_path_count: usize,
        assumptions_vec: Option<Vec<isize>>,
    ) {
        let mut ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        if let Some(n) = n_vars {
            ddnnf.update_n_vars(n);
        }
        let assumptions = assumptions_vec.map(|v| {
            Rc::new(Assumptions::new(
                ddnnf.n_vars(),
                v.iter().map(|i| Literal::from(*i)).collect::<Vec<_>>(),
            ))
        });
        let mut model_counter = ModelCounter::<SemiringInteger>::new(&ddnnf, false);
        if let Some(assumps) = &assumptions {
            model_counter.set_assumptions(Rc::clone(assumps));
        }
        assert_eq!(
            expected_model_count,
            model_counter
                .global_count()
                .as_finite_integer()
                .to_usize_wrapping()
        );
        let mut path_counter = ModelCounter::<SemiringInteger>::new(&ddnnf, true);
        if let Some(assumps) = &assumptions {
            path_counter.set_assumptions(Rc::clone(assumps));
        }
        assert_eq!(
            expected_path_count,
            path_counter
                .global_count()
                .as_finite_integer()
                .to_usize_wrapping()
        );
    }

    #[test]
    fn test_ok() {
        assert_counts(
            "a 1 0\no 2 0\no 3 0\nt 4 0\n1 2 0\n1 3 0\n2 4 -1 0\n2 4 1 0\n3 4 -2 0\n3 4 2 0\n",
            None,
            4,
            4,
        );
    }

    #[test]
    fn test_true_no_vars() {
        assert_counts("t 1 0\n", None, 1, 1);
    }

    #[test]
    fn test_true_one_var() {
        assert_counts("t 1 0\n", Some(1), 2, 1);
    }

    #[test]
    fn test_true_two_vars() {
        assert_counts("t 1 0\n", Some(2), 4, 1);
    }

    #[test]
    fn test_false() {
        assert_counts("f 1 0\n", None, 0, 0);
    }

    #[test]
    fn test_clause() {
        assert_counts(
            r"
                o 1 0
                o 2 0
                t 3 0
                2 3 -1 -2 0
                2 3 1 0
                1 2 0",
            None,
            3,
            2,
        );
    }

    #[test]
    fn test_implied_lit() {
        assert_counts(
            r"
                o 1 0
                o 2 0
                t 3 0
                f 4 0
                2 3 -1 0
                2 4 1 0
                1 2 0",
            Some(2),
            2,
            1,
        );
    }

    #[test]
    fn test_assumptions() {
        let instance = r"
        o 1 0
        a 2 0
        a 3 0
        t 4 0
        1 2 0
        1 3 0
        2 4 1 2 0
        3 4 -1 3 0
        ";
        let check = |assumptions, models, paths| {
            assert_counts_under_assumptions(instance, None, models, paths, assumptions);
        };
        check(None, 4, 2);
        check(Some(vec![-1]), 2, 1);
        check(Some(vec![1]), 2, 1);
        check(Some(vec![-2]), 1, 1);
        check(Some(vec![2]), 3, 2);
        check(Some(vec![-1, -2]), 1, 1);
        check(Some(vec![-1, 2]), 1, 1);
        check(Some(vec![1, -2]), 0, 0);
        check(Some(vec![1, 2]), 2, 1);
        check(Some(vec![-1, -2, -3]), 0, 0);
        check(Some(vec![-1, -2, 3]), 1, 1);
        check(Some(vec![-1, 2, -3]), 0, 0);
        check(Some(vec![-1, 2, 3]), 1, 1);
        check(Some(vec![1, -2, -3]), 0, 0);
        check(Some(vec![1, -2, 3]), 0, 0);
        check(Some(vec![1, 2, -3]), 1, 1);
        check(Some(vec![1, 2, 3]), 1, 1);
    }

    #[test]
    fn test_count_under_assumptions_top() {
        let instance = "t 1 0\n";
        let mut ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        ddnnf.update_n_vars(1);
        assert_counts_under_assumptions("t 1 0\n", Some(1), 2, 1, Some(vec![]));
        assert_counts_under_assumptions("t 1 0\n", Some(1), 1, 1, Some(vec![-1]));
        assert_counts_under_assumptions("t 1 0\n", Some(1), 1, 1, Some(vec![1]));
    }

    #[test]
    fn test_count_under_assumptions_top_2vars() {
        let instance = "t 1 0\n";
        let mut ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        ddnnf.update_n_vars(2);
        assert_counts_under_assumptions("t 1 0\n", Some(2), 4, 1, Some(vec![]));
        assert_counts_under_assumptions("t 1 0\n", Some(2), 2, 1, Some(vec![-1]));
        assert_counts_under_assumptions("t 1 0\n", Some(2), 2, 1, Some(vec![1]));
        assert_counts_under_assumptions("t 1 0\n", Some(2), 2, 1, Some(vec![-2]));
        assert_counts_under_assumptions("t 1 0\n", Some(2), 2, 1, Some(vec![2]));
        assert_counts_under_assumptions("t 1 0\n", Some(2), 1, 1, Some(vec![-1, -2]));
        assert_counts_under_assumptions("t 1 0\n", Some(2), 1, 1, Some(vec![-1, 2]));
        assert_counts_under_assumptions("t 1 0\n", Some(2), 1, 1, Some(vec![1, -2]));
        assert_counts_under_assumptions("t 1 0\n", Some(2), 1, 1, Some(vec![1, 2]));
    }

    #[test]
    fn test_different_semiring_types() {
        let instance = "t 1 0\n";
        let mut ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        ddnnf.update_n_vars(1);
        let counter_int = ModelCounter::<SemiringInteger>::new(&ddnnf, false);
        assert_eq!(
            counter_int
                .global_count()
                .as_finite_integer()
                .to_usize_wrapping(),
            2
        );
        let counter_float = ModelCounter::<Float>::new(&ddnnf, false);
        assert_eq!(counter_float.global_count().to_u32_saturating().unwrap(), 2);
    }

    #[test]
    fn test_max_min() {
        let instance = "a 1 0\no 2 0\nt 3 0\n1 2 0\n2 3 -1 0\n2 3 1 0\n";
        let ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        let semiring = Semiring::new(semiring::max_monoid(), semiring::min_monoid());
        let mut counter = ModelCounter::<SemiringInteger>::new(&ddnnf, false);
        counter.set_semiring(semiring).unwrap();
        let weights = vec![
            Some(SemiringInteger::from(Integer::ONE.to_owned())),
            Some(SemiringInteger::from(Integer::ONE.to_owned())),
        ];
        counter.set_weights(weights).unwrap();
        assert_eq!(
            counter
                .global_count()
                .as_finite_integer()
                .to_usize_wrapping(),
            1
        );
    }

    #[test]
    fn test_default_semiring_with_weights() {
        let instance = "a 1 0\no 2 0\nt 3 0\n1 2 0\n2 3 -1 0\n2 3 1 0\n";
        let mut ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        ddnnf.update_n_vars(1);
        let mut counter = ModelCounter::<SemiringInteger>::new(&ddnnf, false);
        let weights = vec![
            Some(SemiringInteger::from(rug::Integer::from(2))), // Weight for literal 1
            Some(SemiringInteger::from(rug::Integer::from(3))), // Weight for literal -1
        ];
        counter.set_weights(weights).unwrap();
        assert_eq!(counter.global_count().as_finite_integer(), Integer::from(5));
    }

    #[test]
    fn test_assumption_weight() {
        let instance = "a 1 0\nt 2 0\n1 2 0\n";
        let mut ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        ddnnf.update_n_vars(1);
        let mut counter = ModelCounter::<SemiringInteger>::new(&ddnnf, false);
        let weights = vec![
            Some(SemiringInteger::from(rug::Integer::from(2))),
            Some(SemiringInteger::from(rug::Integer::from(3))),
        ];
        counter.set_weights(weights).unwrap();
        counter.set_assumptions(Rc::new(Assumptions::new(1, vec![Literal::from(1)])));
        assert_eq!(counter.global_count().as_finite_integer(), Integer::from(2));
    }

    #[test]
    fn test_false_min_prod() {
        let instance = "f 1 0\n";
        let mut ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        ddnnf.update_n_vars(1);
        let mut counter = ModelCounter::<Float>::new(&ddnnf, false);
        let weights = vec![Some(Float::zero()), Some(Float::zero())];
        counter.set_weights(weights).unwrap();
        counter
            .set_semiring(Semiring::new(
                semiring::min_monoid(),
                semiring::product_monoid(),
            ))
            .unwrap();
        assert_eq!(counter.global_count(), &Float::plus_infinity());
    }

    #[test]
    fn test_false_assumptions_max_prod() {
        let instance = "o 1 0\na 2 0\nt 3 0\n1 2 0\n2 3 1 2 0";
        let ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        let mut counter = ModelCounter::<Float>::new(&ddnnf, false);
        let weights = vec![None, None, None, Some(Float::zero())];
        counter.set_weights(weights).unwrap();
        counter
            .set_semiring(Semiring::new(
                semiring::max_monoid(),
                semiring::product_monoid(),
            ))
            .unwrap();
        counter.set_assumptions(Rc::new(Assumptions::new(2, vec![Literal::from(-1)])));
        assert_eq!(counter.global_count(), &Float::minus_infinity());
    }

    #[test]
    fn test_false_assumptions_max_prod_bis() {
        let instance = "o 1 0\na 2 0\nt 3 0\n1 2 0\n2 3 1 2 0";
        let ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        let mut counter = ModelCounter::<Float>::new(&ddnnf, false);
        let weights = vec![None, None, None, Some(Float::zero())];
        counter.set_weights(weights).unwrap();
        counter
            .set_semiring(Semiring::new(
                semiring::max_monoid(),
                semiring::product_monoid(),
            ))
            .unwrap();
        counter.set_assumptions(Rc::new(Assumptions::new(
            2,
            vec![Literal::from(-1), Literal::from(-2)],
        )));
        assert_eq!(counter.global_count(), &Float::minus_infinity());
    }

    fn float_count(
        instance: &str,
        sum: semiring::Monoid<Float>,
        weights: &[(isize, f64)],
        assumptions: &[isize],
    ) -> Float {
        let ddnnf = D4Reader::default().read(instance.as_bytes()).unwrap();
        let mut w = vec![None; ddnnf.n_vars() << 1];
        for (l, x) in weights {
            w[Literal::from(*l).into_usize()] = Some(Float::with_val(53, *x));
        }
        let mut counter = ModelCounter::<Float>::new(&ddnnf, false);
        counter
            .set_semiring(Semiring::new(sum, semiring::product_monoid()))
            .unwrap();
        counter.set_weights(w).unwrap();
        if !assumptions.is_empty() {
            let a = assumptions.iter().map(|l| Literal::from(*l)).collect();
            counter.set_assumptions(Rc::new(Assumptions::new(ddnnf.n_vars(), a)));
        }
        counter.global_count().clone()
    }

    #[test]
    fn test_float_zero_weight_on_edge_to_false() {
        const INSTANCE: &str = "o 1 0\nf 2 0\n1 2 1 0\n";
        let min = float_count(INSTANCE, semiring::min_monoid(), &[(1, 0.)], &[]);
        assert_eq!(min, Float::plus_infinity());
        let max = float_count(INSTANCE, semiring::max_monoid(), &[(1, 0.)], &[]);
        assert_eq!(max, Float::minus_infinity());
    }

    #[test]
    fn test_float_zero_weight_free_var_on_falsified_edge() {
        const INSTANCE: &str = "o 1 0\nt 2 0\no 3 0\n1 3 -1 0\n1 2 1 0\n3 2 2 0\n3 2 -2 0\n";
        let min = float_count(INSTANCE, semiring::min_monoid(), &[(2, 0.)], &[-1]);
        assert_eq!(min, Float::zero());
        let max = float_count(
            INSTANCE,
            semiring::max_monoid(),
            &[(2, 0.), (-2, 0.)],
            &[-1],
        );
        assert_eq!(max, Float::zero());
    }

    #[test]
    fn test_float_zero_weight_free_var_on_edge_to_false() {
        const INSTANCE: &str = "o 1 0\nt 2 0\nf 3 0\no 4 0\n1 4 -1 0\n1 3 1 0\n4 2 2 0\n4 2 -2 0\n";
        let min = float_count(INSTANCE, semiring::min_monoid(), &[(2, 0.)], &[]);
        assert_eq!(min, Float::zero());
        let max = float_count(INSTANCE, semiring::max_monoid(), &[(2, 0.), (-2, 0.)], &[]);
        assert_eq!(max, Float::zero());
    }
}
