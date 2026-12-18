use super::*;
use SurvivalMethod::*;
use statrs::distribution::{ContinuousCDF, Normal};

struct Row {
    time: f64,
    event: bool,
    group: usize,
    index: usize,
}
fn p(z: f64) -> f64 {
    2. * Normal::standard().sf(z.abs())
}
pub(super) fn run(t: &Table, id: &str, q: &Survival, cancel: &AtomicBool) -> Result<Step> {
    let err = |code| diagnostic(code, Some(id), Some("survival"), json!({}));
    let cols: Vec<_> = q.columns().into_iter().map(|n| t.column(n)).collect();
    if matches!(&q.method,Cox(xs) if xs.is_empty()||xs.len()>12) {
        return Err(err("COX_SIZE"));
    }
    let mut groups = Vec::new();
    let mut rows = Vec::new();
    for (i, index) in t.rows().enumerate() {
        if i % BLOCK == 0 {
            check(cancel)?
        }
        let (Some(time), Some(e)) = (cols[0].get(index), cols[1].get(index)) else {
            continue;
        };
        if time < 0. || !(e == 0. || e == 1.) {
            return Err(err("SURVIVAL_CODE"));
        }
        if cols[2..].iter().any(|c| c.get(index).is_none()) {
            continue;
        }
        let mut group = 0;
        if matches!(q.method, LogRank(_)) {
            let v = cols[2].get(index).unwrap();
            if !groups.contains(&v) {
                groups.push(v)
            }
            if groups.len() > 2 {
                return Err(err("SURVIVAL_GROUPS"));
            }
            group = usize::from(v != groups[0]);
        }
        rows.push(Row {
            time,
            event: e == 1.,
            group,
            index,
        })
    }
    if rows.is_empty() {
        return Err(err("SURVIVAL_EMPTY"));
    }
    if matches!(q.method, LogRank(_)) && groups.len() != 2 {
        return Err(err("SURVIVAL_GROUPS"));
    }
    rows.sort_unstable_by(|a, b| a.time.total_cmp(&b.time));
    let mut r = SurvivalReport {
        n: rows.len() as u64,
        missing: (t.count() - rows.len()) as u64,
        events: rows.iter().filter(|x| x.event).count() as u64,
        curves: vec![],
        terms: vec![],
        concordance: None,
        log_rank: None,
        horizon: 0.,
    };
    if let Cox(xs) = &q.method {
        if r.events <= xs.len() as u64 {
            return Err(err("COX_FIT"));
        }
        r.terms = cox(&rows, xs, &cols[2..], id, cancel)?;
        let scores: Vec<f64> = rows
            .iter()
            .map(|row| {
                r.terms
                    .iter()
                    .zip(&cols[2..])
                    .map(|(h, c)| h.beta * c.get(row.index).unwrap())
                    .sum()
            })
            .collect();
        r.concordance = concordance(&rows, &scores, cancel)?;
    } else {
        r.horizon = f64::INFINITY;
        let mut risk = [0u64; 2];
        for (g, count) in risk.iter_mut().enumerate().take(groups.len().max(1)) {
            let name = if groups.is_empty() {
                "Total".into()
            } else {
                cols[2]
                    .labels
                    .as_ref()
                    .map_or_else(|| groups[g].to_string(), |l| l[groups[g] as usize].clone())
            };
            *count = rows.iter().filter(|x| x.group == g).count() as u64;
            r.horizon = r
                .horizon
                .min(rows.iter().rev().find(|x| x.group == g).unwrap().time);
            r.curves.push(SurvivalCurve {
                name,
                n: *count,
                events: 0,
                median: None,
                rmst: 0.,
                points: vec![],
            });
        }
        let (mut s, mut green, mut last) = ([1.; 2], [0.; 2], [0.; 2]);
        let (mut diff, mut var) = (0., 0.);
        for block in rows.chunk_by(|a, b| a.time == b.time) {
            check(cancel)?;
            let time = block[0].time;
            let (mut d, mut c) = ([0u64; 2], [0u64; 2]);
            for x in block {
                if x.event {
                    d[x.group] += 1
                } else {
                    c[x.group] += 1
                }
            }
            let y = (risk[0] + risk[1]) as f64;
            let deaths = (d[0] + d[1]) as f64;
            let f = risk[0] as f64 / y;
            diff += d[0] as f64 - deaths * f;
            if y > 1. {
                var += deaths * f * (1. - f) * (y - deaths) / (y - 1.)
            }
            for (g, curve) in r.curves.iter_mut().enumerate() {
                if d[g] + c[g] == 0 {
                    continue;
                }
                let end = time.min(r.horizon);
                curve.rmst += (end - last[g]) * s[g];
                last[g] = end;
                curve.events += d[g];
                let n = risk[g] as f64;
                let a = d[g] as f64;
                s[g] *= 1. - a / n;
                if s[g] <= 0.5 + 1e-14 {
                    curve.median.get_or_insert(time);
                }
                if n > a {
                    green[g] += a / n / (n - a)
                }
                let prob = s[g];
                let (lower, upper) = if prob > 0. && prob < 1. {
                    let width = 1.95996398454 * green[g].sqrt() / prob.ln().abs();
                    (prob.powf(width.exp()), prob.powf((-width).exp()))
                } else {
                    (prob, prob)
                };
                curve.points.push(SurvivalPoint {
                    time,
                    risk: risk[g],
                    events: d[g],
                    censored: c[g],
                    probability: prob,
                    lower,
                    upper,
                });
                risk[g] -= d[g] + c[g];
            }
        }
        if groups.len() == 2 {
            if var <= 0. {
                return Err(err("SURVIVAL_VARIANCE"));
            }
            r.log_rank = Some(p(diff / var.sqrt()));
        }
    }
    Ok(Step::Survival {
        id: id.into(),
        survival: Arc::new(r),
    })
}

// Efron partial likelihood. Accumulate risk moments once per Newton iteration.
fn cox(
    rows: &[Row],
    names: &[String],
    cols: &[&Data],
    id: &str,
    cancel: &AtomicBool,
) -> Result<Vec<Hazard>> {
    let fail = || diagnostic("COX_FIT", Some(id), Some("survival"), json!({}));
    let k = names.len();
    let n = rows.len() as f64;
    let mut x = Vec::with_capacity(rows.len() * k);
    let mut scales = vec![];
    for c in cols {
        let mean = rows.iter().map(|r| c.get(r.index).unwrap()).sum::<f64>() / n;
        let sd = (rows
            .iter()
            .map(|r| (c.get(r.index).unwrap() - mean).powi(2))
            .sum::<f64>()
            / n)
            .sqrt();
        if !(sd > 0. && sd.is_finite()) {
            return Err(fail());
        }
        scales.push((mean, sd));
    }
    for row in rows {
        for (c, (m, s)) in cols.iter().zip(&scales) {
            x.push((c.get(row.index).unwrap() - m) / s)
        }
    }
    let mut b = vec![0.; k];
    let size = 1 + k + k * k;
    let mut risk = vec![0.; size];
    let mut tied = risk.clone();
    for _ in 0..50 {
        let mut score = vec![0.; k];
        let mut info = vec![vec![0.; 2 * k]; k];
        risk.fill(0.);
        let mut end = rows.len();
        for block in rows.chunk_by(|a, b| a.time == b.time).rev() {
            check(cancel)?;
            end -= block.len();
            tied.fill(0.);
            let mut deaths = 0;
            for (i, row) in block.iter().enumerate() {
                let v = &x[(end + i) * k..(end + i + 1) * k];
                let w = v.iter().zip(&b).map(|(a, b)| a * b).sum::<f64>().exp();
                if row.event {
                    deaths += 1;
                    for j in 0..k {
                        score[j] += v[j]
                    }
                }
                for m in std::iter::once(&mut risk).chain(row.event.then_some(&mut tied)) {
                    m[0] += w;
                    for j in 0..k {
                        m[1 + j] += w * v[j];
                        for l in 0..k {
                            m[1 + k + j * k + l] += w * v[j] * v[l]
                        }
                    }
                }
            }
            for a in 0..deaths {
                let moment = |i: usize| risk[i] - tied[i] * a as f64 / deaths as f64;
                let z = moment(0);
                if z <= 0. || !z.is_finite() {
                    return Err(fail());
                }
                for j in 0..k {
                    let avg = moment(1 + j) / z;
                    score[j] -= avg;
                    for (l, entry) in info[j][..k].iter_mut().enumerate() {
                        *entry += moment(1 + k + j * k + l) / z - avg * moment(1 + l) / z;
                    }
                }
            }
        }
        // Invert the positive definite information matrix; reject singular fits.
        for (i, row) in info.iter_mut().enumerate() {
            row[k + i] = 1.
        }
        for j in 0..k {
            let pivot = info[j][j];
            if pivot < 1e-9 || !pivot.is_finite() {
                return Err(fail());
            }
            for v in &mut info[j] {
                *v /= pivot
            }
            let base = info[j].clone();
            for (i, row) in info.iter_mut().enumerate() {
                if i != j {
                    let factor = row[j];
                    for (v, w) in row.iter_mut().zip(&base) {
                        *v -= factor * w
                    }
                }
            }
        }
        let delta: Vec<f64> = info
            .iter()
            .map(|row| row[k..].iter().zip(&score).map(|(u, v)| u * v).sum())
            .collect();
        let norm = delta.iter().map(|v| v.abs()).fold(0., f64::max);
        if norm < 1e-9 {
            return (0..k)
                .map(|i| {
                    let beta = b[i] / scales[i].1;
                    let se = info[i][k + i].sqrt() / scales[i].1;
                    let lower = (beta - 1.95996398454 * se).exp();
                    let upper = (beta + 1.95996398454 * se).exp();
                    if !upper.is_finite() || lower <= 0. || se <= 0. {
                        return Err(fail());
                    }
                    Ok(Hazard {
                        name: names[i].clone(),
                        beta,
                        se,
                        ratio: beta.exp(),
                        lower,
                        upper,
                        p: p(beta / se),
                    })
                })
                .collect();
        }
        for (v, d) in b.iter_mut().zip(delta) {
            *v += d / norm.max(1.)
        }
    }
    Err(fail())
}

// Harrell C in O(n log n). At each event time the comparison set contains
// later observations and those censored at this time, but no tied deaths.
fn concordance(rows: &[Row], scores: &[f64], cancel: &AtomicBool) -> Result<Option<f64>> {
    let mut levels = scores.to_vec();
    levels.sort_unstable_by(f64::total_cmp);
    levels.dedup();
    let mut tree = vec![0u64; levels.len() + 1];
    let rank = |i: usize| 1 + levels.partition_point(|v| *v < scores[i]);
    let (mut total, mut pairs, mut twice) = (0u64, 0u64, 0u64);
    let mut start = rows.len();
    for block in rows.chunk_by(|a, b| a.time == b.time).rev() {
        check(cancel)?;
        start -= block.len();
        for events in [false, true] {
            if events {
                let prefix = |mut i: usize| {
                    let mut n = 0;
                    while i > 0 {
                        n += tree[i];
                        i &= i - 1;
                    }
                    n
                };
                for (i, row) in block.iter().enumerate() {
                    if row.event {
                        let k = rank(start + i);
                        twice += prefix(k - 1) + prefix(k);
                        pairs += total;
                    }
                }
            }
            for (i, row) in block.iter().enumerate() {
                if row.event == events {
                    let mut k = rank(start + i);
                    while k < tree.len() {
                        tree[k] += 1;
                        k += k.isolate_lowest_one();
                    }
                    total += 1;
                }
            }
        }
    }
    Ok((pairs > 0).then(|| twice as f64 / (2. * pairs as f64)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(event: &[f64], method: SurvivalMethod) -> Result<Step> {
        let mut t = Table {
            len: 4,
            ..Default::default()
        };
        for (name, values) in [
            ("t", vec![1., 2., 2., 4.]),
            ("e", event.to_vec()),
            ("x", vec![1.; 4]),
        ] {
            t.columns.push((
                name.into(),
                Arc::new(Data {
                    values,
                    valid: vec![true; 4],
                    ..Default::default()
                }),
            ));
        }
        run(
            &t,
            "r",
            &Survival {
                time: "t".into(),
                event: "e".into(),
                method,
            },
            &AtomicBool::new(false),
        )
    }
    #[test]
    fn validate_censoring() {
        let Ok(Step::Survival { survival: r, .. }) = sample(&[0.; 4], KaplanMeier) else {
            panic!()
        };
        assert_eq!(r.curves[0].median, None);
        assert_eq!(r.curves[0].rmst, 4.);
        assert!(sample(&[1., 2., 1., 0.], KaplanMeier).is_err());
        assert!(sample(&[1.; 4], Cox(vec!["x".into()])).is_err());
        assert!(sample(&[1.; 4], LogRank("x".into())).is_err());
    }
}
