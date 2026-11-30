//! Dense `T x T` sequence-space matrices and the stacked linear solve of general equilibrium.

#[derive(Clone, Debug, PartialEq)]
pub struct Mat {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<f64>,
}

impl Mat {
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            data: vec![0.0; rows * cols],
        }
    }

    pub fn identity(n: usize) -> Self {
        Self::shift(n, 0)
    }

    /// `(S x)_t = x_(t - k)`: a lag for `k > 0`, a lead for `k < 0`, zero outside `0..n`.
    pub fn shift(n: usize, k: isize) -> Self {
        let mut m = Self::zeros(n, n);
        for t in 0..n {
            let s = t as isize - k;
            if (0..n as isize).contains(&s) {
                m.set(t, s as usize, 1.0);
            }
        }
        m
    }

    pub fn get(&self, i: usize, j: usize) -> f64 {
        self.data[i * self.cols + j]
    }

    pub fn set(&mut self, i: usize, j: usize, x: f64) {
        self.data[i * self.cols + j] = x;
    }

    pub fn mul(&self, b: &Mat) -> Mat {
        assert_eq!(self.cols, b.rows);
        let mut out = Mat::zeros(self.rows, b.cols);
        for i in 0..self.rows {
            for k in 0..self.cols {
                let x = self.get(i, k);
                if x == 0.0 {
                    continue;
                }
                let row = &b.data[k * b.cols..(k + 1) * b.cols];
                let dst = &mut out.data[i * b.cols..(i + 1) * b.cols];
                for (d, y) in dst.iter_mut().zip(row) {
                    *d += x * y;
                }
            }
        }
        out
    }

    pub fn mul_vec(&self, x: &[f64]) -> Vec<f64> {
        assert_eq!(self.cols, x.len());
        (0..self.rows)
            .map(|i| {
                let row = &self.data[i * self.cols..(i + 1) * self.cols];
                row.iter().zip(x).map(|(a, b)| a * b).sum()
            })
            .collect()
    }

    pub fn add(&self, b: &Mat) -> Mat {
        self.zip(b, |x, y| x + y)
    }

    pub fn sub(&self, b: &Mat) -> Mat {
        self.zip(b, |x, y| x - y)
    }

    pub fn scale(&self, k: f64) -> Mat {
        Mat {
            rows: self.rows,
            cols: self.cols,
            data: self.data.iter().map(|x| k * x).collect(),
        }
    }

    fn zip(&self, b: &Mat, f: impl Fn(f64, f64) -> f64) -> Mat {
        assert_eq!((self.rows, self.cols), (b.rows, b.cols));
        Mat {
            rows: self.rows,
            cols: self.cols,
            data: self
                .data
                .iter()
                .zip(&b.data)
                .map(|(x, y)| f(*x, *y))
                .collect(),
        }
    }

    /// Stack `blocks[i][j]`, all of equal shape, into one matrix.
    pub fn block(blocks: &[Vec<Mat>]) -> Mat {
        let (br, bc) = (blocks[0][0].rows, blocks[0][0].cols);
        let mut out = Mat::zeros(blocks.len() * br, blocks[0].len() * bc);
        for (bi, row) in blocks.iter().enumerate() {
            for (bj, m) in row.iter().enumerate() {
                assert_eq!((m.rows, m.cols), (br, bc));
                for i in 0..br {
                    for j in 0..bc {
                        out.set(bi * br + i, bj * bc + j, m.get(i, j));
                    }
                }
            }
        }
        out
    }

    /// Solve `self X = b` by LU with partial pivoting.
    pub fn solve(&self, b: &Mat) -> Result<Mat, String> {
        let n = self.rows;
        assert_eq!(n, self.cols);
        assert_eq!(n, b.rows);
        let mut a = self.data.clone();
        let mut x = b.clone();
        let m = x.cols;
        for k in 0..n {
            let p = (k..n)
                .max_by(|&i, &j| a[i * n + k].abs().total_cmp(&a[j * n + k].abs()))
                .expect("nonempty");
            if a[p * n + k] == 0.0 {
                return Err("singular H_U".into());
            }
            if p != k {
                for j in 0..n {
                    a.swap(k * n + j, p * n + j);
                }
                for j in 0..m {
                    x.data.swap(k * m + j, p * m + j);
                }
            }
            let pivot = a[k * n + k];
            for i in k + 1..n {
                let f = a[i * n + k] / pivot;
                if f == 0.0 {
                    continue;
                }
                for j in k..n {
                    a[i * n + j] -= f * a[k * n + j];
                }
                for j in 0..m {
                    x.data[i * m + j] -= f * x.data[k * m + j];
                }
            }
        }
        for k in (0..n).rev() {
            let pivot = a[k * n + k];
            for j in 0..m {
                let mut s = x.data[k * m + j];
                for i in k + 1..n {
                    s -= a[k * n + i] * x.data[i * m + j];
                }
                x.data[k * m + j] = s / pivot;
            }
        }
        Ok(x)
    }

    /// Rows `i * n .. (i + 1) * n` of a stacked matrix, as one block.
    pub fn row_block(&self, i: usize, n: usize) -> Mat {
        Mat {
            rows: n,
            cols: self.cols,
            data: self.data[i * n * self.cols..(i + 1) * n * self.cols].to_vec(),
        }
    }
}

/// General-equilibrium response `dU = -H_U^{-1} H_Z` for stacked target and unknown paths.
pub fn ge_response(h_u: &Mat, h_z: &Mat) -> Result<Mat, String> {
    Ok(h_u.solve(h_z)?.scale(-1.0))
}
