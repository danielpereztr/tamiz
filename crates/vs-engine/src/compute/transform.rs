use super::*;

pub(super) fn apply(
    table: &Table,
    column: &str,
    op: Arithmetic,
    id: &str,
    cancelled: &AtomicBool,
) -> Result<Data> {
    let source = table.column(column);
    let mut output = Data {
        labels: None,
        values: vec![0.0; table.len],
        valid: vec![false; table.len],
        missing: table.count() as u64,
    };
    let error = |code| diagnostic(code, Some(id), Some("expr"), json!({}));
    let mut put = |row: usize, value: f64| -> Result<()> {
        if !value.is_finite() {
            return Err(error("NUMERIC_OVERFLOW"));
        }
        output.values[row] = value;
        output.valid[row] = true;
        output.missing -= 1;
        Ok(())
    };
    match op {
        Arithmetic::Standardize => {
            let (mut n, mut mean, mut m2) = (0usize, 0.0, 0.0);
            for (i, row) in table.rows().enumerate() {
                if i % BLOCK == 0 {
                    check(cancelled)?;
                }
                if let Some(x) = source.get(row) {
                    n += 1;
                    let delta = x - mean;
                    mean += delta / n as f64;
                    m2 += delta * (x - mean);
                }
            }
            if !m2.is_finite() {
                return Err(error("NUMERIC_OVERFLOW"));
            }
            if n < 2 || m2 <= 0.0 {
                return Err(error("UNDEFINED_SCALE"));
            }
            let sd = (m2 / (n - 1) as f64).sqrt();
            for (i, row) in table.rows().enumerate() {
                if i % BLOCK == 0 {
                    check(cancelled)?;
                }
                if let Some(x) = source.get(row) {
                    put(row, (x - mean) / sd)?;
                }
            }
        }
        Arithmetic::Rank => {
            let mut rows = Vec::new();
            for (i, row) in table.rows().enumerate() {
                if i % BLOCK == 0 {
                    check(cancelled)?;
                }
                if source.valid[row] {
                    rows.push(row);
                }
            }
            rows.sort_unstable_by(|&a, &b| source.values[a].total_cmp(&source.values[b]));
            let mut start = 0;
            while start < rows.len() {
                check(cancelled)?;
                let mut end = start + 1;
                while end < rows.len() && source.values[rows[start]] == source.values[rows[end]] {
                    end += 1;
                }
                let rank = (start + 1 + end) as f64 / 2.0;
                for &row in &rows[start..end] {
                    put(row, rank)?;
                }
                start = end;
            }
        }
        Arithmetic::MovingAverage { window } if (2..=365).contains(&window) => {
            let k = usize::from(window);
            let mut ring = vec![None; k];
            let mut count = 0usize;
            let (mut sum, mut correction) = (0.0_f64, 0.0_f64);
            for (i, row) in table.rows().enumerate() {
                if i % BLOCK == 0 {
                    check(cancelled)?;
                }
                let next = source.get(row);
                let old = std::mem::replace(&mut ring[i % k], next);
                count = count + usize::from(next.is_some()) - usize::from(old.is_some());
                for x in [old.map(|v: f64| -v), next].into_iter().flatten() {
                    let new = sum + x;
                    correction += if sum.abs() >= x.abs() {
                        (sum - new) + x
                    } else {
                        (x - new) + sum
                    };
                    sum = new;
                }
                if count == k {
                    put(row, (sum + correction) / k as f64)?;
                }
            }
        }
        _ => return Err(error("INVALID_PARAMETER")),
    }
    Ok(output)
}
