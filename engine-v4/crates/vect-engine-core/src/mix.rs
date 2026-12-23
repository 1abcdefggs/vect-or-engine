// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L6. Rows as weighted sums of rows, and single rows given back.
//! WHY plain numbers: the host knows which items are linked and why; the engine learns nothing about relations.
use crate::error::{EngineError, Result};
use crate::vectors::VectorSpace;
use rayon::prelude::*;
use std::collections::HashSet;

/// The sum for `refs[i]` of `mix_rows`: entries `start[i]..start[i + 1]` of `to` (indexes into `refs`) and `weight`.
/// WHY flat arrays: they cross N-API without one object per row.
#[derive(Clone, Copy, Debug)]
pub struct Mix<'a> {
    pub start: &'a [u32],
    pub to: &'a [u32],
    pub weight: &'a [f32],
}

impl Mix<'_> {
    /// Everything that is refused, checked before any row is read.
    fn check(&self, refs: &[String]) -> std::result::Result<(), String> {
        let n = refs.len();
        if self.start.len() != n + 1 {
            return Err(format!(
                "start has {} values, not refs + 1 = {}",
                self.start.len(),
                n + 1
            ));
        }
        if self.to.len() != self.weight.len() {
            return Err("to and weight differ in length".into());
        }
        if self.start[0] != 0 {
            return Err("start does not begin with 0".into());
        }
        if self.start.windows(2).any(|w| w[0] > w[1]) {
            return Err("start descends".into());
        }
        if self.start[n] as usize != self.to.len() {
            return Err("start does not end at the length of to".into());
        }
        if self.to.iter().any(|&j| j as usize >= n) {
            return Err("to holds an index outside refs".into());
        }
        if self.weight.iter().any(|w| !w.is_finite() || *w < 0.0) {
            return Err("a weight is negative or not finite".into());
        }
        let mut seen = HashSet::with_capacity(n);
        if let Some(r) = refs.iter().find(|r| !seen.insert(r.as_str())) {
            return Err(format!("ref {r:?} appears twice"));
        }
        Ok(())
    }
}

impl VectorSpace {
    /// A copy of the space in which the row of `refs[i]` is the weighted sum of its entries, scaled to length 1,
    /// and the number of rows replaced. All sums read the rows of `self`.
    /// An entry whose ref has no row adds its weight to the row being made (WHY: a package may hold vectors for a
    /// part of its items, and a missing neighbour must not weaken the rest). A `refs[i]` without a row or without
    /// entries is left out; a sum of length 0 or not finite keeps the old row.
    pub fn mixed(&self, refs: &[String], mix: Mix) -> Result<(VectorSpace, usize)> {
        mix.check(refs).map_err(EngineError::InvalidArg)?;
        let dim = self.info.dimensions;
        let row_of: Vec<Option<usize>> = refs
            .iter()
            .map(|r| self.by_ref.get(r).map(|&row| row as usize))
            .collect();
        // WHY by row: the matrix is then written in disjoint chunks, one task each.
        let mut made: Vec<Option<usize>> = vec![None; self.rows()];
        for (i, row) in row_of.iter().enumerate() {
            if let Some(row) = *row {
                if mix.start[i] < mix.start[i + 1] {
                    made[row] = Some(i);
                }
            }
        }
        let old = |row: usize| &self.data[row * dim..(row + 1) * dim];
        let mut data = self.data.clone();
        let replaced = data
            .par_chunks_mut(dim)
            .zip(made.par_iter())
            .enumerate()
            .map_init(
                || vec![0f64; dim],
                |sum, (row, (out, made))| {
                    let Some(i) = *made else { return 0 };
                    sum.fill(0.0);
                    for k in mix.start[i] as usize..mix.start[i + 1] as usize {
                        let source = row_of[mix.to[k] as usize].unwrap_or(row);
                        let w = f64::from(mix.weight[k]);
                        for (s, &x) in sum.iter_mut().zip(old(source)) {
                            *s += w * f64::from(x);
                        }
                    }
                    // WHY f64: large weights must not overflow before the scaling.
                    let len = sum.iter().map(|x| x * x).sum::<f64>().sqrt();
                    if !len.is_finite() || len == 0.0 {
                        return 0;
                    }
                    for (o, s) in out.iter_mut().zip(sum.iter()) {
                        *o = (s / len) as f32;
                    }
                    1
                },
            )
            .sum();
        Ok((self.with_data(data), replaced))
    }

    /// The unit vectors of single rows, in the order asked; None for an unknown ref.
    pub fn row_vectors(&self, refs: &[String]) -> Vec<Option<Vec<f32>>> {
        let dim = self.info.dimensions;
        refs.iter()
            .map(|r| {
                self.by_ref.get(r).map(|&row| {
                    let at = row as usize * dim;
                    self.data[at..at + dim].to_vec()
                })
            })
            .collect()
    }
}
