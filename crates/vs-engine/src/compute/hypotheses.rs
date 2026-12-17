use super::*;
use TestKind::*;
use statrs::distribution::{
    Binomial, ChiSquared, ContinuousCDF, Discrete, FisherSnedecor, Hypergeometric, Normal,
    StudentsT,
};

fn tails(tail: Tail, left: f64, right: f64) -> f64 {
    match tail {
        Tail::Both => 2. * left.min(right),
        Tail::Less => left,
        Tail::Greater => right,
    }
}
fn moments(x: &[f64]) -> (f64, f64) {
    let origin = x[0];
    let delta = x.iter().map(|v| v - origin).sum::<f64>() / x.len() as f64;
    (
        origin + delta,
        x.iter().map(|v| ((v - origin) - delta).powi(2)).sum(),
    )
}
// Average ranks and sum of tie corrections, shared by the four rank tests.
fn ranks(x: &[f64]) -> (Vec<f64>, f64) {
    let mut idx: Vec<_> = (0..x.len()).collect();
    idx.sort_unstable_by(|&i, &j| x[i].total_cmp(&x[j]));
    let mut r = vec![0.; x.len()];
    let mut ties = 0.;
    let mut i = 0;
    while i < idx.len() {
        let mut j = i + 1;
        while j < idx.len() && x[idx[i]] == x[idx[j]] {
            j += 1
        }
        for &k in &idx[i..j] {
            r[k] = (i + j + 1) as f64 / 2.;
        }
        let t = (j - i) as f64;
        ties += t * t * t - t;
        i = j;
    }
    (r, ties)
}
fn levels(x: &[f64], limit: usize) -> Option<Vec<f64>> {
    let mut levels = Vec::new();
    for &v in x {
        if !levels.contains(&v) {
            if levels.len() == limit {
                return None;
            }
            levels.push(v)
        }
    }
    levels.sort_by(f64::total_cmp);
    Some(levels)
}
fn label(d: &Data, v: f64) -> String {
    d.labels
        .as_ref()
        .and_then(|s| s.get(v as usize))
        .cloned()
        .unwrap_or_else(|| v.to_string())
}
fn exact(
    dist: &impl Discrete<u64, f64>,
    range: std::ops::RangeInclusive<u64>,
    obs: u64,
    tail: Tail,
    cancel: &AtomicBool,
) -> Result<f64> {
    let cutoff = dist.ln_pmf(obs) + 1e-7;
    let mut p = 0.;
    for k in range {
        if k % 4096 == 0 {
            check(cancel)?
        }
        let lp = dist.ln_pmf(k);
        if match tail {
            Tail::Both => lp <= cutoff,
            Tail::Less => k <= obs,
            Tail::Greater => k >= obs,
        } {
            p += lp.exp()
        }
    }
    Ok(p)
}
fn extent(v: &[f64]) -> [f64; 2] {
    v.iter()
        .fold([v[0], v[0]], |[a, b], &n| [a.min(n), b.max(n)])
}
fn histogram(x: &[f64]) -> TestPlot {
    let [lo, hi] = extent(x);
    let count = (x.len() as f64).sqrt().ceil().clamp(3., 32.) as usize;
    let bins = counts(x, lo, hi, count);
    TestPlot::Histogram { lo, hi, bins }
}
fn counts(x: &[f64], lo: f64, hi: f64, count: usize) -> Vec<u64> {
    let mut bins = vec![0; count];
    for v in x {
        let idx = ((v - lo) / (hi - lo) * count as f64) as usize;
        bins[idx.min(count - 1)] += 1;
    }
    bins
}
pub(super) fn run(t: &Table, id: &str, q: &Hypothesis, cancel: &AtomicBool) -> Result<Step> {
    let err = |code: &str| diagnostic(code, Some(id), Some("test"), json!({}));
    let invalid = || err("TEST_UNDEFINED");
    let groups = || err("TEST_GROUPS");
    let binary = || err("TEST_BINARY");
    let k = q.kind;
    let tail = q.tail;
    let h = q.null;
    if !(0.0001..=0.5).contains(&q.alpha)
        || !h.is_finite()
        || (k.reference().is_none() && h != 0.)
        || (k.omnibus() && tail != Tail::Both)
        || (!k.single() && q.x == q.y)
    {
        return Err(err("TEST_SETTINGS"));
    }
    let a = t.column(&q.x);
    let b = if k.single() { a } else { t.column(&q.y) };
    let mut x = Vec::new();
    let mut y = Vec::new();
    for (i, row) in t.rows().enumerate() {
        if i % BLOCK == 0 {
            check(cancel)?
        }
        if let (Some(v), Some(w)) = (a.get(row), b.get(row)) {
            x.push(v);
            if !k.single() {
                y.push(w)
            }
        }
    }
    if x.is_empty() {
        return Err(err("NO_VALID_VALUES"));
    }
    let n = x.len() as f64;
    let mut r = TestReport {
        plot: None,
        n: x.len() as u64,
        missing: (t.count() - x.len()) as u64,
        p: 0.,
        symbol: String::new(),
        standardized: None,
        statistic: 0.,
        estimate: None,
        df: vec![],
        interval: None,
        groups: vec![],
        contingency: None,
        sparse: false,
        zeros: 0,
    };
    let mut samples = Vec::new();
    if k.grouped() {
        let multi = matches!(k, Anova | KruskalWallis);
        let levels = levels(&y, if multi { 128 } else { 2 }).ok_or_else(groups)?;
        if levels.len() < 2 {
            return Err(groups());
        }
        samples.resize_with(levels.len(), Vec::new);
        for (i, (&value, &g)) in x.iter().zip(&y).enumerate() {
            if i % BLOCK == 0 {
                check(cancel)?
            }
            samples[levels.partition_point(|v| *v < g)].push(value);
        }
        let mut ordered: Vec<_> = levels.into_iter().zip(samples).collect();
        if b.labels.is_some() {
            ordered.sort_by_cached_key(|(v, _)| label(b, *v));
        }
        samples = Vec::with_capacity(ordered.len());
        for (v, sample) in ordered {
            let (mean, ss) = moments(&sample);
            let summary = match k {
                VarianceRatio if sample.len() > 1 => ss / (sample.len() - 1) as f64,
                MannWhitney | KruskalWallis => {
                    let mut vals = sample.clone();
                    let mid = vals.len() / 2;
                    let (left, pivot, _) = vals.select_nth_unstable_by(mid, f64::total_cmp);
                    if sample.len() % 2 == 0 {
                        *pivot / 2. + left.iter().copied().fold(f64::NEG_INFINITY, f64::max) / 2.
                    } else {
                        *pivot
                    }
                }
                _ => mean,
            };
            if !summary.is_finite() {
                return Err(invalid());
            }
            r.groups.push((label(b, v), sample.len(), summary));
            samples.push(sample)
        }
    }
    let normal = Normal::standard();
    let alpha = q.alpha / 2.;
    let mut ztest = |z: f64| {
        r.standardized = Some(z);
        tails(tail, normal.cdf(z), normal.sf(z))
    };
    let (symbol, stat, p) = match k {
        OneT | PairedT | Student | Welch | Variance | VarianceRatio => {
            if k == PairedT {
                for (v, w) in x.iter_mut().zip(&y) {
                    *v -= w
                }
            }
            if k.single() || k == PairedT {
                r.plot = Some(histogram(&x));
            }
            let first = if k.grouped() { &samples[0] } else { &x };
            let n1 = first.len() as f64;
            if n1 < 2. {
                return Err(invalid());
            }
            let (m, s) = moments(first);
            let v = s / (n1 - 1.);
            let (m2, n2, v2) = if k.grouped() {
                let n2 = samples[1].len() as f64;
                if n2 < 2. {
                    return Err(invalid());
                }
                let (mean, ss) = moments(&samples[1]);
                (mean, n2, ss / (n2 - 1.))
            } else {
                (0., 2., 0.)
            };
            if k == Variance || k == VarianceRatio {
                if h <= 0. || v <= 0. || k == VarianceRatio && v2 <= 0. {
                    return Err(invalid());
                }
                r.df.push(n1 - 1.);
                if k == Variance {
                    let d = ChiSquared::new(n1 - 1.).map_err(|_| invalid())?;
                    let z = s / h;
                    r.estimate = Some(v);
                    r.interval = Some([s / d.inverse_cdf(1. - alpha), s / d.inverse_cdf(alpha)]);
                    ("χ²", z, tails(tail, d.cdf(z), d.sf(z)))
                } else {
                    r.df.push(n2 - 1.);
                    let d = FisherSnedecor::new(n1 - 1., n2 - 1.).map_err(|_| invalid())?;
                    let ratio = v / v2;
                    let z = ratio / h;
                    r.estimate = Some(ratio);
                    r.interval = Some([
                        ratio / d.inverse_cdf(1. - alpha),
                        ratio / d.inverse_cdf(alpha),
                    ]);
                    ("F", z, tails(tail, d.cdf(z), d.sf(z)))
                }
            } else {
                let (se, df) = match k {
                    Student => {
                        let df = n1 + n2 - 2.;
                        (((s + v2 * (n2 - 1.)) / df * (1. / n1 + 1. / n2)).sqrt(), df)
                    }
                    Welch => {
                        let (u, w) = (v / n1, v2 / n2);
                        (
                            (u + w).sqrt(),
                            (u + w).powi(2) / (u * u / (n1 - 1.) + w * w / (n2 - 1.)),
                        )
                    }
                    _ => ((v / n1).sqrt(), n1 - 1.),
                };
                if se <= 0. || !df.is_finite() {
                    return Err(invalid());
                }
                let d = StudentsT::new(0., 1., df).map_err(|_| invalid())?;
                let effect = m - m2;
                let z = (effect - h) / se;
                let margin = d.inverse_cdf(1. - alpha) * se;
                r.df.push(df);
                r.estimate = Some(effect);
                r.interval = Some([effect - margin, effect + margin]);
                ("t", z, tails(tail, d.cdf(z), d.sf(z)))
            }
        }
        Anova | KruskalWallis | MannWhitney => {
            let g = samples.len() as f64;
            if k == Anova {
                let mut between = 0.;
                let mut within = 0.;
                let mean = moments(&x).0;
                for s in &samples {
                    let (m, ss) = moments(s);
                    between += s.len() as f64 * (m - mean).powi(2);
                    within += ss;
                }
                if within <= 0. || n <= g {
                    return Err(invalid());
                }
                let f = between / (g - 1.) / (within / (n - g));
                r.df = vec![g - 1., n - g];
                r.estimate = Some(between / (between + within));
                ("F", f, FisherSnedecor::new(g - 1., n - g).unwrap().sf(f))
            } else {
                let sorted: Vec<_> = samples.iter().flatten().copied().collect();
                let (rank, ties) = ranks(&sorted);
                let correction = 1. - ties / (n.powi(3) - n);
                if correction <= 0. {
                    return Err(invalid());
                }
                if k == MannWhitney {
                    let a = samples[0].len() as f64;
                    let b = n - a;
                    let u = rank[..samples[0].len()].iter().sum::<f64>() - a * (a + 1.) / 2.;
                    let z = (u - a * b / 2.) / (a * b * (n + 1.) * correction / 12.).sqrt();
                    r.estimate = Some(u / (a * b));
                    ("U", u, ztest(z))
                } else {
                    let mut offset = 0;
                    let mut sum = 0.;
                    for s in &samples {
                        let end = offset + s.len();
                        let nr = s.len() as f64;
                        sum += nr
                            * (rank[offset..end].iter().sum::<f64>() / nr - (n + 1.) / 2.).powi(2);
                        offset = end
                    }
                    let h = 12. * sum / (n * (n + 1.) * correction);
                    r.df.push(g - 1.);
                    ("H", h, ChiSquared::new(g - 1.).unwrap().sf(h))
                }
            }
        }
        Wilcoxon => {
            let dif: Vec<_> = x
                .iter()
                .zip(y)
                .map(|(v, w)| v - w - h)
                .filter(|&d| d != 0.)
                .collect();
            r.zeros = x.len() - dif.len();
            r.n = dif.len() as u64;
            if dif.is_empty() {
                return Err(invalid());
            }
            let (rank, ties) = ranks(&dif.iter().map(|d| d.abs()).collect::<Vec<_>>());
            let n = dif.len() as f64;
            let w = rank
                .iter()
                .zip(dif)
                .filter_map(|(v, d)| (d > 0.).then_some(v))
                .sum::<f64>();
            let z =
                (w - n * (n + 1.) / 4.) / (n * (n + 1.) * (2. * n + 1.) / 24. - ties / 48.).sqrt();
            ("V", w, ztest(z))
        }
        Pearson | Spearman => {
            if n < 3. {
                return Err(invalid());
            }
            if k == Spearman {
                x = ranks(&x).0;
                y = ranks(&y).0
            }
            // Bound the preview, but always compute the coefficient from all pairs.
            let step = x.len().div_ceil(512);
            r.plot = Some(TestPlot::Scatter {
                x: extent(&x),
                y: extent(&y),
                points: x
                    .iter()
                    .zip(&y)
                    .step_by(step)
                    .map(|(&a, &b)| [a, b])
                    .collect(),
            });
            let (mx, sx) = moments(&x);
            let (my, sy) = moments(&y);
            if sx <= 0. || sy <= 0. {
                return Err(invalid());
            }
            let cor = (x
                .iter()
                .zip(y)
                .map(|(v, w)| (v - mx) * (w - my))
                .sum::<f64>()
                / sx.sqrt()
                / sy.sqrt())
            .clamp(-1., 1.);
            r.estimate = Some(cor);
            r.df.push(n - 2.);
            if n > 3. && k == Pearson {
                let z = cor.atanh();
                let m = normal.inverse_cdf(1. - alpha) / (n - 3.).sqrt();
                r.interval = Some([(z - m).tanh(), (z + m).tanh()])
            }
            let z = cor * ((n - 2.) / (1. - cor * cor)).sqrt();
            r.standardized = z.is_finite().then_some(z);
            let d = StudentsT::new(0., 1., n - 2.).unwrap();
            (
                if k == Pearson { "r" } else { "ρ" },
                cor,
                tails(tail, d.cdf(z), d.sf(z)),
            )
        }
        Binomial | Proportions | McNemar => {
            if x.iter().any(|&v| v != 0. && v != 1.)
                || k == McNemar && y.iter().any(|&v| v != 0. && v != 1.)
            {
                return Err(binary());
            }
            if k == Binomial {
                if h <= 0. || h >= 1. {
                    return Err(err("TEST_SETTINGS"));
                }
                let cnt = x.iter().sum::<f64>();
                r.estimate = Some(cnt / n);
                let d = Binomial::new(h, r.n).unwrap();
                let beta = |a, b, p| {
                    statrs::distribution::Beta::new(a, b)
                        .unwrap()
                        .inverse_cdf(p)
                };
                r.interval = Some([
                    if cnt == 0. {
                        0.
                    } else {
                        beta(cnt, n - cnt + 1., alpha)
                    },
                    if cnt == n {
                        1.
                    } else {
                        beta(cnt + 1., n - cnt, 1. - alpha)
                    },
                ]);
                ("k", cnt, exact(&d, 0..=r.n, cnt as u64, tail, cancel)?)
            } else if k == McNemar {
                let mut a = 0_f64;
                let mut b = 0_f64;
                for (v, w) in x.iter().zip(&y) {
                    if v > w {
                        a += 1.
                    } else if v < w {
                        b += 1.
                    }
                }
                if a + b == 0. {
                    return Err(invalid());
                }
                let z = (a - b).powi(2) / (a + b);
                r.df.push(1.);
                r.plot = Some(TestPlot::Changes {
                    up: b as u64,
                    down: a as u64,
                });
                r.sparse = a + b < 25.;
                r.estimate = Some((a - b) / n);
                ("χ²", z, ChiSquared::new(1.).unwrap().sf(z))
            } else {
                let pooled = x.iter().sum::<f64>() / n;
                let a = samples[0].len() as f64;
                let b = n - a;
                if pooled == 0. || pooled == 1. {
                    return Err(invalid());
                }
                let diff = samples[0].iter().sum::<f64>() / a - samples[1].iter().sum::<f64>() / b;
                r.estimate = Some(diff);
                r.sparse = a.min(b) * pooled.min(1. - pooled) < 5.;
                let z = diff / (pooled * (1. - pooled) * (1. / a + 1. / b)).sqrt();
                ("z", z, ztest(z))
            }
        }
        ChiSquare | Fisher => {
            let limit = if k == Fisher { 2 } else { 128 };
            let mut rows = levels(&x, limit).ok_or_else(groups)?;
            let mut cols = levels(&y, limit).ok_or_else(groups)?;
            if rows.len() < 2 || cols.len() < 2 {
                return Err(groups());
            }
            let mut counts = vec![vec![0.; cols.len()]; rows.len()];
            let mut row = vec![0.; rows.len()];
            let mut col = vec![0.; cols.len()];
            for (v, w) in x.iter().zip(&y) {
                let i = rows.partition_point(|z| z < v);
                let j = cols.partition_point(|z| z < w);
                counts[i][j] += 1.;
                row[i] += 1.;
                col[j] += 1.;
            }
            // The one-sided Fisher alternative must not flip when input rows are reordered.
            if k == Fisher {
                if a.labels.is_some() && label(a, rows[0]) > label(a, rows[1]) {
                    rows.swap(0, 1);
                    row.swap(0, 1);
                    counts.swap(0, 1);
                }
                if b.labels.is_some() && label(b, cols[0]) > label(b, cols[1]) {
                    cols.swap(0, 1);
                    col.swap(0, 1);
                    for cells in &mut counts {
                        cells.swap(0, 1);
                    }
                }
            }
            r.contingency = Some(Contingency {
                rows: rows.iter().map(|&v| label(a, v)).collect(),
                columns: cols.iter().map(|&v| label(b, v)).collect(),
                counts: counts.clone(),
            });
            if k == Fisher {
                let obs = counts[0][0] as u64;
                let d = Hypergeometric::new(r.n, row[0] as u64, col[0] as u64).unwrap();
                (
                    "a",
                    obs as f64,
                    exact(
                        &d,
                        (row[0] + col[0] - n).max(0.) as u64..=row[0].min(col[0]) as u64,
                        obs,
                        tail,
                        cancel,
                    )?,
                )
            } else {
                let mut z = 0.;
                for (i, &ri) in row.iter().enumerate() {
                    for (j, &cj) in col.iter().enumerate() {
                        let e = ri * cj / n;
                        r.sparse |= e < 5.;
                        z += (counts[i][j] - e).powi(2) / e
                    }
                }
                let df = ((row.len() - 1) * (col.len() - 1)) as f64;
                r.df.push(df);
                r.estimate = Some((z / (n * (row.len().min(col.len()) - 1) as f64)).sqrt());
                ("χ²", z, ChiSquared::new(df).unwrap().sf(z))
            }
        }
    };
    check(cancel)?;
    if matches!(k, Student | Welch | Anova | MannWhitney | KruskalWallis) {
        use vs_contract::GroupPlot;
        let range = extent(&x);
        let dots = x.len() <= 128;
        let distributions = samples
            .into_iter()
            .map(|sample| {
                if dots {
                    GroupPlot::Points(sample)
                } else {
                    GroupPlot::Counts(counts(&sample, range[0], range[1], 24))
                }
            })
            .collect();
        r.plot = Some(TestPlot::Groups {
            range,
            distributions,
        });
    }
    r.symbol = symbol.into();
    r.statistic = stat;
    r.p = p.clamp(0., 1.);
    if !r.p.is_finite() || r.metrics().iter().any(|(_, v)| !v.is_finite()) {
        return Err(invalid());
    }
    Ok(Step::Test {
        id: id.into(),
        report: Box::new(r),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn evaluate(kind: TestKind, x: &[f64], y: &[f64], null: f64) -> Result<Box<TestReport>> {
        let mut t = Table {
            len: x.len(),
            ..Table::default()
        };
        for (name, values) in [("a", x), ("b", y)] {
            let mut d = Data::default();
            for &v in values {
                d.push(v.is_finite().then_some(v))
            }
            t.columns.push((name.into(), Arc::new(d)));
        }
        let q = Hypothesis {
            kind,
            x: "a".into(),
            y: "b".into(),
            tail: Tail::Both,
            alpha: 0.05,
            null,
        };
        let Step::Test { report, .. } = run(&t, "a", &q, &AtomicBool::new(false))? else {
            unreachable!()
        };
        Ok(report)
    }
    #[test]
    fn group_plot_preserves_counts() {
        use vs_contract::GroupPlot;
        for n in [128, 129] {
            let mut x: Vec<_> = (0..n).map(|i| i as f64).collect();
            x.push(f64::NAN);
            let y: Vec<_> = (0..=n).map(|i| (i % 2) as f64).collect();
            let r = evaluate(Student, &x, &y, 0.).unwrap();
            let Some(TestPlot::Groups {
                range,
                distributions,
            }) = r.plot
            else {
                panic!()
            };
            assert_eq!(range, [0., (n - 1) as f64]);
            assert_eq!(distributions.len(), 2);
            for (g, d) in r.groups.iter().zip(distributions) {
                match d {
                    GroupPlot::Points(v) => {
                        assert_eq!(n, 128);
                        assert_eq!(v.len(), g.1)
                    }
                    GroupPlot::Counts(b) => {
                        assert_eq!(n, 129);
                        assert_eq!(b.iter().sum::<u64>(), g.1 as u64)
                    }
                }
            }
        }
    }
    #[test]
    fn boundaries() {
        let x = [2., 4., 6., f64::NAN];
        let y = [1., 2., f64::NAN, 0.];
        let r = evaluate(OneT, &x, &[], 4.).unwrap();
        assert_eq!((r.n, r.missing, r.statistic, r.p), (3, 1, 0., 1.));
        let r = evaluate(PairedT, &x, &y, 0.).unwrap();
        assert_eq!((r.n, r.missing, r.estimate), (2, 2, Some(1.5)));
        assert!(evaluate(Welch, &x, &y, 0.).is_err());
        assert!(evaluate(Pearson, &x, &[1.; 4], 0.).is_err());
        assert!(evaluate(Binomial, &x, &[], 0.5).is_err());
        assert!(evaluate(Variance, &x, &[], 0.).is_err());
        let r = evaluate(Binomial, &[1.; 5], &[], 0.5).unwrap();
        assert!((r.p - 0.0625).abs() < 1e-12);
        assert_eq!(r.interval.unwrap()[1], 1.);
        assert!(evaluate(Wilcoxon, &x, &x, 0.).is_err());
        let r = evaluate(Pearson, &[1., 2., 3., 4.], &[4., 3., 2., 1.], 0.).unwrap();
        assert!(r.p < 1e-12);
    }
}
