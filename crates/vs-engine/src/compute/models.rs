use super::*;

const WIDTH: usize = 16;
type Row = smallvec::SmallVec<[f64; 16]>;
type Vector = [f64; WIDTH];

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

// Incremental QR with Givens rotations keeps only the triangular factor.
fn least_squares(
    rows: &[(Row, f64)],
    dimensions: usize,
    cancelled: &AtomicBool,
) -> Result<(Vec<f64>, Vec<Vec<f64>>)> {
    let mut r = vec![vec![0.0_f64; dimensions + 1]; dimensions];
    for (index, (row, y)) in rows.iter().enumerate() {
        let mut x = row.clone();
        if index % BLOCK == 0 {
            check(cancelled)?;
        }
        x[dimensions] = *y;
        for i in 0..dimensions {
            let norm = r[i][i].hypot(x[i]);
            if norm == 0.0 {
                continue;
            }
            let (c, s) = (r[i][i] / norm, x[i] / norm);
            for (a, b) in r[i][i..=dimensions].iter_mut().zip(&mut x[i..=dimensions]) {
                (*a, *b) = (c * *a + s * *b, c * *b - s * *a);
            }
        }
    }
    let mut weights = vec![0.0; dimensions];
    for i in (0..dimensions).rev() {
        if r[i][i].abs() < 1e-10 * (rows.len() as f64).sqrt() {
            return Err(diagnostic("COLLINEAR", None, Some("expr"), json!({})));
        }
        weights[i] =
            (r[i][dimensions] - dot(&r[i][..dimensions], &weights[..dimensions])) / r[i][i];
    }
    Ok((weights, r))
}

struct Layer {
    neurons: Vec<(Vector, f64)>,
    inputs: usize,
}

impl Layer {
    fn new(inputs: usize, count: usize) -> Self {
        let neurons = (0..count)
            .map(|i| {
                let mut weights = [0.0; WIDTH];
                for (j, w) in weights[..inputs].iter_mut().enumerate() {
                    *w = if inputs == 1 {
                        1.0
                    } else {
                        ((i * 37 + j * 97 + 11) as f64).sin() / (inputs as f64).sqrt()
                    };
                }
                (weights, 1.5 - 3.0 * (i as f64 + 0.5) / count as f64)
            })
            .collect();
        Self { neurons, inputs }
    }

    fn forward(&self, x: &Vector) -> Vector {
        let mut out = [0.0; WIDTH];
        for (z, (w, b)) in out.iter_mut().zip(&self.neurons) {
            *z = (dot(&w[..self.inputs], x) + b).tanh();
        }
        out
    }

    fn backward(&mut self, x: &Vector, out: &Vector, gradient: &Vector) -> Vector {
        let mut previous = [0.0; WIDTH];
        for (i, (w, b)) in self.neurons.iter_mut().enumerate() {
            let delta = gradient[i] * (1.0 - out[i] * out[i]);
            for j in 0..self.inputs {
                previous[j] += delta * w[j];
                w[j] -= delta * x[j];
            }
            *b -= delta;
        }
        previous
    }
}

struct Predictor {
    layers: Vec<Layer>,
    weights: Vec<f64>,
    bias: f64,
    width: usize,
    logistic: bool,
}

impl Predictor {
    fn forward(&self, x: Vector) -> ([Vector; 3], f64) {
        let mut activations = [x, [0.0; WIDTH], [0.0; WIDTH]];
        for (i, layer) in self.layers.iter().enumerate() {
            activations[i + 1] = layer.forward(&activations[i]);
        }
        let score = self.bias + dot(&self.weights[..self.width], &activations[self.layers.len()]);
        (
            activations,
            if self.logistic {
                1.0 / (1.0 + (-score).exp())
            } else {
                score
            },
        )
    }

    fn train(
        &mut self,
        rows: &[(Row, f64)],
        epochs: usize,
        cancelled: &AtomicBool,
    ) -> Result<Vec<[f64; 2]>> {
        let mut history = Vec::new();
        for epoch in 0..epochs {
            check(cancelled)?;
            let rate = 0.035
                / (self.width as f64).sqrt()
                / if self.logistic {
                    (1.0 + epoch as f64).sqrt()
                } else {
                    1.0
                };
            for i in 0..rows.len() {
                let (x, y) = &rows[(i + epoch * 17) % rows.len()];
                let (a, p) = self.forward(x[..WIDTH].try_into().unwrap());
                let delta = rate * (p - y).clamp(-5.0, 5.0);
                self.bias -= delta;
                let mut gradient = [0.0; WIDTH];
                for (j, w) in self.weights[..self.width].iter_mut().enumerate() {
                    gradient[j] = delta * *w;
                    *w -= delta * a[self.layers.len()][j];
                }
                for (j, layer) in self.layers.iter_mut().enumerate().rev() {
                    gradient = layer.backward(&a[j], &a[j + 1], &gradient);
                }
            }
            if epoch % epochs.div_ceil(40) == 0 || epoch + 1 == epochs {
                let mse = rows
                    .iter()
                    .map(|(x, y)| (self.forward(x[..WIDTH].try_into().unwrap()).1 - y).powi(2))
                    .sum::<f64>()
                    / rows.len() as f64;
                history.push([(epoch + 1) as f64, mse.sqrt()]);
            }
        }
        Ok(history)
    }
}

pub(super) fn fit(
    table: &Table,
    id: &str,
    inputs: &[String],
    target: &str,
    operator: Arithmetic,
    cancelled: &AtomicBool,
) -> Result<(Data, ModelReport)> {
    let fail = |code| diagnostic(code, Some(id), Some("expr"), json!({}));
    if inputs.iter().any(|x| x == target) {
        return Err(fail("MODEL_COLUMNS"));
    }
    let columns: Vec<_> = inputs.iter().map(|x| table.column(x)).collect();
    let dimensions = columns.len();
    let ys = table.column(target);
    let read = |row| {
        let mut x = Row::from_elem(0., WIDTH.max(dimensions + 1));
        for (v, column) in x.iter_mut().zip(&columns) {
            *v = column.get(row)?;
        }
        Some(x)
    };
    let multi = operator == Arithmetic::Multinomial;
    let logistic = matches!(operator, Arithmetic::Logistic { .. });
    let mut means = Row::from_elem(0., WIDTH.max(dimensions + 1));
    let mut scales = vec![0.; dimensions];
    let (mut my, mut sy, mut training, mut validation) = (0.0, 0.0, 0usize, 0usize);
    let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut classes = [false; 2];
    for (i, row) in table.rows().enumerate() {
        if i % BLOCK == 0 {
            check(cancelled)?;
        }
        let Some((x, y)) = read(row).zip(ys.get(row)) else {
            continue;
        };
        if logistic && y != 0.0 && y != 1.0 {
            return Err(fail("BINARY_TARGET"));
        }
        min = min.min(x[0]);
        max = max.max(x[0]);
        if (training + validation + 1).is_multiple_of(5) {
            validation += 1;
            continue;
        }
        training += 1;
        if logistic {
            classes[y as usize] = true;
        }
        let dy = if multi { 0. } else { y - my };
        my += dy / training as f64;
        sy += dy * (y - my);
        for j in 0..dimensions {
            let dx = x[j] - means[j];
            means[j] += dx / training as f64;
            scales[j] += dx * (x[j] - means[j]);
        }
    }
    if validation < 2 || training <= dimensions {
        return Err(fail("MODEL_TOO_FEW"));
    }
    if logistic && !classes.iter().all(|v| *v) {
        return Err(fail("BINARY_TARGET"));
    }
    if !matches!(operator, Arithmetic::Linear | Arithmetic::Ridge { .. }) && training > 4096 {
        return Err(fail("MODEL_LIMIT"));
    }
    if training > 1_000_000 {
        return Err(fail("RESOURCE_LIMIT"));
    }
    for scale in &mut scales[..dimensions] {
        if *scale <= 0.0 {
            return Err(fail("CONSTANT_INPUT"));
        }
        *scale = (*scale / training as f64).sqrt();
    }
    sy = (sy / training as f64).sqrt();
    if !sy.is_finite() || scales.iter().any(|v| !v.is_finite()) {
        return Err(fail("NUMERIC_OVERFLOW"));
    }
    if sy == 0.0 {
        sy = 1.0;
    }
    if logistic || multi {
        sy = 1.0;
    }
    let offset = if logistic || multi { 0.0 } else { my };
    let normalize = |mut x: Row| {
        for j in 0..dimensions {
            x[j] = (x[j] - means[j]) / scales[j];
        }
        x
    };
    let mut rows = Vec::with_capacity(training);
    let mut complete = 0usize;
    for (i, row) in table.rows().enumerate() {
        if i % BLOCK == 0 {
            check(cancelled)?;
        }
        if let Some((x, y)) = read(row).zip(ys.get(row)) {
            complete += 1;
            if !complete.is_multiple_of(5) {
                rows.push((normalize(x), (y - offset) / sy));
            }
        }
    }
    if multi {
        let classifier = Softmax::train(&rows, dimensions, cancelled, id)?;
        let mut output = Data {
            labels: ys.labels.clone(),
            values: vec![0.; table.len],
            valid: vec![false; table.len],
            missing: 0,
        };
        let labels = classifier
            .classes
            .iter()
            .map(|v| {
                ys.labels
                    .as_ref()
                    .and_then(|names| names.get(*v as usize))
                    .cloned()
                    .unwrap_or_else(|| v.to_string())
            })
            .collect::<Vec<_>>();
        let mut counts = vec![vec![0; labels.len()]; labels.len()];
        let (mut correct, mut loss, mut brier, mut baseline) = (0, 0., 0., 0.);
        complete = 0;
        for (i, row) in table.rows().enumerate() {
            if i % BLOCK == 0 {
                check(cancelled)?
            }
            let Some(x) = read(row) else {
                output.missing += 1;
                continue;
            };
            let probs = classifier.probabilities(normalize(x)[..WIDTH].try_into().unwrap());
            if probs.iter().any(|v| !v.is_finite()) {
                return Err(fail("NUMERIC_OVERFLOW"));
            }
            let best = (0..labels.len())
                .max_by(|a, b| probs[*a].total_cmp(&probs[*b]))
                .unwrap();
            output.values[row] = classifier.classes[best];
            output.valid[row] = true;
            if let Some(y) = ys.get(row) {
                complete += 1;
                if complete.is_multiple_of(5) {
                    let actual = classifier
                        .classes
                        .iter()
                        .position(|v| *v == y)
                        .ok_or_else(|| fail("MULTI_TARGET"))?;
                    counts[actual][best] += 1;
                    correct += usize::from(best == actual);
                    loss -= probs[actual].max(f64::MIN_POSITIVE).ln();
                    for (j, prob) in probs.iter().take(labels.len()).enumerate() {
                        let truth = if actual == j { 1. } else { 0. };
                        brier += (prob - truth).powi(2);
                        baseline += (classifier.priors[j] - truth).powi(2);
                    }
                }
            }
        }
        let n = validation as f64;
        let accuracy = correct as f64 / n;
        return Ok((
            output,
            ModelReport {
                network: None,
                multiclass: Some(MulticlassReport {
                    labels,
                    counts,
                    accuracy,
                    log_loss: loss / n,
                }),
                training,
                validation,
                excluded: table.count() - training - validation,
                fit: None,
                coefficients: vec![],
                confusion: None,
                history: vec![],
                mae: 1. - accuracy,
                r_squared: None,
                multiple: dimensions > 1,
                slope: None,
                intercept: None,
                rmse: (brier / n).sqrt(),
                baseline_rmse: (baseline / n).sqrt(),
                observations: vec![],
                curve: vec![],
            },
        ));
    }
    let mut model = Predictor {
        layers: vec![],
        weights: vec![0.; WIDTH],
        bias: 0.0,
        width: dimensions,
        logistic,
    };
    let mut threshold = 0.5;
    let mut triangular = None;
    let epochs = match operator {
        Arithmetic::Neighbors { k }
            if k > 0
                && k as usize <= training
                && table.count().saturating_mul(training) <= 24_000_000 =>
        {
            0
        }
        Arithmetic::Neighbors { k } if k as usize > training || k == 0 => {
            return Err(fail("NEIGHBORS_K"));
        }
        Arithmetic::Neighbors { .. } => return Err(fail("MODEL_LIMIT")),
        Arithmetic::Linear | Arithmetic::Ridge { .. } => {
            if let Arithmetic::Ridge { lambda } = operator {
                if lambda == 0 {
                    return Err(fail("INVALID_PARAMETER"));
                }
                for j in 0..dimensions {
                    let mut x = Row::from_elem(0., WIDTH.max(dimensions + 1));
                    x[j] = (lambda as f64).sqrt();
                    rows.push((x, 0.));
                }
            }
            let (weights, r) = least_squares(&rows, dimensions, cancelled).map_err(|mut err| {
                if let Failure::Diagnostic(d) = &mut err {
                    d.node = Some(id.into());
                }
                err
            })?;
            model.weights = weights;
            if operator == Arithmetic::Linear {
                triangular = Some(r);
            }
            0
        }
        Arithmetic::Logistic { threshold: t } if t <= 100 => {
            threshold = t as f64 / 100.0;
            150
        }
        Arithmetic::Neural { hidden, epochs } | Arithmetic::Deep { hidden, epochs, .. }
            if (1..=16).contains(&hidden) && (1..=500).contains(&epochs) =>
        {
            model.width = hidden as usize;
            model.layers.push(Layer::new(dimensions, model.width));
            if let Arithmetic::Deep { second, .. } = operator {
                if !(1..=16).contains(&second) {
                    return Err(fail("INVALID_PARAMETER"));
                }
                model.layers.push(Layer::new(model.width, second as usize));
                model.width = second as usize;
            }
            epochs as usize
        }
        _ => return Err(fail("INVALID_PARAMETER")),
    };
    let mut history = model.train(&rows, epochs, cancelled)?;
    for point in &mut history {
        point[1] *= sy;
    }
    let parametric = model.layers.is_empty() && !matches!(operator, Arithmetic::Neighbors { .. });
    let coefficients: Vec<_> = if parametric {
        inputs
            .iter()
            .enumerate()
            .map(|(j, name)| (name.clone(), model.weights[j] * sy / scales[j]))
            .collect()
    } else {
        Vec::new()
    };
    let intercept = offset + sy * model.bias
        - coefficients
            .iter()
            .enumerate()
            .map(|(j, (_, b))| means[j] * b)
            .sum::<f64>();
    if !intercept.is_finite() || history.iter().any(|v| !v[1].is_finite()) {
        return Err(fail("NUMERIC_OVERFLOW"));
    }
    let mut distances = Vec::new();
    let mut predict = |x| {
        let z = normalize(x);
        let y = if let Arithmetic::Neighbors { k } = operator {
            distances.clear();
            for (i, (other, _)) in rows.iter().enumerate() {
                let d = (0..dimensions)
                    .map(|j| (other[j] - z[j]).powi(2))
                    .sum::<f64>();
                distances.push((d, i));
            }
            let k = k as usize;
            distances.select_nth_unstable_by(k - 1, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            distances[..k].iter().map(|(_, i)| rows[*i].1).sum::<f64>() / k as f64
        } else {
            if model.layers.is_empty() && !logistic {
                dot(&model.weights, &z[..dimensions])
            } else {
                model.forward(z[..WIDTH].try_into().unwrap()).1
            }
        };
        offset + sy * y
    };
    let mut output = Data {
        labels: None,
        values: vec![0.0; table.len],
        valid: vec![false; table.len],
        missing: 0,
    };
    let mut observations = Vec::new();
    let mut confusion = [[0; 2]; 2];
    let (mut error, mut baseline, mut absolute, mut avg, mut total) = (0.0, 0.0, 0.0, 0.0, 0.0);
    complete = 0;
    for (i, row) in table.rows().enumerate() {
        if i % BLOCK == 0 {
            check(cancelled)?;
        }
        let Some(x) = read(row) else {
            output.missing += 1;
            continue;
        };
        let p = predict(x.clone());
        if !p.is_finite() {
            return Err(fail("NUMERIC_OVERFLOW"));
        }
        output.values[row] = p;
        output.valid[row] = true;
        if let Some(y) = ys.get(row) {
            complete += 1;
            if observations.len() < 150 {
                observations.push([if dimensions > 1 { p } else { x[0] }, y]);
            }
            if complete.is_multiple_of(5) {
                if logistic {
                    confusion[y as usize][usize::from(p >= threshold)] += 1;
                }
                error += (y - p).powi(2);
                baseline += (y - my).powi(2);
                absolute += (y - p).abs();
                let delta = y - avg;
                avg += delta / (complete / 5) as f64;
                total += delta * (y - avg);
            }
        }
    }
    if !(error + baseline + total).is_finite() {
        return Err(fail("NUMERIC_OVERFLOW"));
    }
    let mut curve = Vec::new();
    if dimensions == 1 {
        for i in 0..=64 {
            let t = i as f64 / 64.0;
            let mut x = means.clone();
            x[0] = min * (1.0 - t) + max * t;
            curve.push([x[0], predict(x)]);
        }
    } else {
        let lo = observations
            .iter()
            .flatten()
            .copied()
            .fold(f64::INFINITY, f64::min);
        let hi = observations
            .iter()
            .flatten()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        curve = vec![[lo, lo], [hi, hi]];
    }
    let fit = if let Some(r) = triangular
        && training > dimensions + 1
    {
        use statrs::distribution::{ContinuousCDF, FisherSnedecor, StudentsT};
        let df = training - dimensions - 1;
        let mut rss = 0.;
        let mut tss = 0.;
        for (i, (x, y)) in rows.iter().enumerate() {
            if i % BLOCK == 0 {
                check(cancelled)?;
            }
            rss += (y - dot(&model.weights[..dimensions], &x[..dimensions])).powi(2);
            tss += y * y;
        }
        let residual_error = sy * (rss / df as f64).sqrt();
        let r2 = (tss > 0.).then(|| (1. - rss / tss).clamp(0., 1.));
        let adjusted = r2.map(|v| 1. - (1. - v) * (training - 1) as f64 / df as f64);
        let student = StudentsT::new(0., 1., df as f64).unwrap();
        let critical = student.inverse_cdf(0.975);
        let regular = rss > tss * (64. * f64::EPSILON).powi(2);
        let f_test = (regular && tss > 0.).then(|| {
            let f = (tss - rss).max(0.) / dimensions as f64 / (rss / df as f64);
            (
                f,
                FisherSnedecor::new(dimensions as f64, df as f64)
                    .unwrap()
                    .sf(f),
            )
        });
        let mut terms = Vec::new();
        for (k, b) in std::iter::once(intercept)
            .chain(coefficients.iter().map(|c| c.1))
            .enumerate()
        {
            // Solve Rᵀz = contrast in the original units. The centered
            // intercept is orthogonal to the standardized predictors.
            let mut z = vec![0.; dimensions];
            for j in 0..dimensions {
                let contrast = if k == 0 {
                    -means[j]
                } else if k == j + 1 {
                    1.
                } else {
                    0.
                };
                let prior = (0..j).map(|i| r[i][j] * z[i]).sum::<f64>();
                z[j] = (contrast / scales[j] - prior) / r[j][j];
            }
            let se = residual_error
                * (dot(&z, &z) + if k == 0 { 1. / training as f64 } else { 0. }).sqrt();
            let interval = [b - critical * se, b + critical * se];
            if !interval.iter().all(|v| v.is_finite()) {
                return Err(fail("NUMERIC_OVERFLOW"));
            }
            let test = (regular && se > 0. && (b / se).is_finite())
                .then(|| (b / se, 2. * student.sf((b / se).abs())));
            terms.push(TermTest { se, test, interval });
        }
        Some(LinearFit {
            df,
            residual_error,
            r2,
            adjusted,
            f_test,
            terms,
        })
    } else {
        None
    };
    Ok((
        output,
        ModelReport {
            network: (!model.layers.is_empty()).then(|| {
                let mut layers: Vec<_> = model
                    .layers
                    .iter()
                    .map(|layer| {
                        layer
                            .neurons
                            .iter()
                            .map(|(w, b)| (w[..layer.inputs].to_vec(), *b))
                            .collect()
                    })
                    .collect();
                layers.push(vec![(model.weights[..model.width].to_vec(), model.bias)]);
                vs_contract::Network {
                    inputs: inputs.to_vec(),
                    layers,
                    scaling: (0..dimensions).map(|j| [means[j], scales[j]]).collect(),
                    output: [offset, sy],
                }
            }),
            multiclass: None,
            fit,
            training,
            validation,
            excluded: table.count() - training - validation,
            slope: if dimensions == 1 && !logistic {
                coefficients.first().map(|c| c.1)
            } else {
                None
            },
            intercept: parametric.then_some(intercept),
            rmse: (error / validation as f64).sqrt(),
            baseline_rmse: (baseline / validation as f64).sqrt(),
            mae: absolute / validation as f64,
            r_squared: (!logistic && total > 0.0)
                .then(|| 1.0 - error / total)
                .filter(|v| v.is_finite()),
            coefficients,
            confusion: logistic.then_some(confusion),
            history,
            multiple: dimensions > 1,
            curve,
            observations,
        },
    ))
}

// Multinomial logit with a shared softmax denominator. The last coordinate
// is the intercept. Only training data determine scaling and class frequencies.
struct Softmax {
    classes: Vec<f64>,
    weights: Vec<Vector>,
    priors: Vec<f64>,
    d: usize,
}
impl Softmax {
    fn probabilities(&self, mut x: Vector) -> Vector {
        x[self.d] = 1.;
        let mut p = [0.; WIDTH];
        let scores = &mut p[..self.classes.len()];
        for (s, w) in scores.iter_mut().zip(&self.weights) {
            *s = dot(&x[..=self.d], &w[..=self.d]);
        }
        let max = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        for s in &mut *scores {
            *s = (*s - max).exp();
        }
        let sum = scores.iter().sum::<f64>();
        for s in scores {
            *s /= sum;
        }
        p
    }
    fn train(rows: &[(Row, f64)], d: usize, cancelled: &AtomicBool, id: &str) -> Result<Self> {
        let mut classes = Vec::new();
        for (_, y) in rows {
            let y = *y;
            if !classes.contains(&y) {
                classes.push(y)
            }
            if classes.len() > WIDTH {
                break;
            }
        }
        let k = classes.len();
        if !(3..=WIDTH).contains(&k) {
            return Err(diagnostic(
                "MULTI_TARGET",
                Some(id),
                Some("target"),
                json!({}),
            ));
        }
        classes.sort_by(f64::total_cmp);
        let mut model = Self {
            classes,
            weights: vec![[0.; WIDTH]; k],
            priors: vec![0.; k],
            d,
        };
        let n = rows.len() as f64;
        let targets = rows
            .iter()
            .map(|(_, y)| model.classes.iter().position(|v| v == y).unwrap())
            .collect::<Vec<_>>();
        for &j in &targets {
            model.priors[j] += 1. / n;
        }
        let mut gradient = vec![[0.; WIDTH]; k];
        // Accelerated gradient on mean cross-entropy. For standardized
        // predictors the Hessian norm is at most (d+1)/2.
        let mut previous = model.weights.clone();
        for iteration in 0..500 {
            check(cancelled)?;
            gradient.fill([0.; WIDTH]);
            for ((row, _), &target) in rows.iter().zip(&targets) {
                let mut x: Vector = row[..WIDTH].try_into().unwrap();
                x[d] = 1.;
                let p = model.probabilities(x);
                for j in 0..k {
                    let delta = p[j] - if j == target { 1. } else { 0. };
                    for (g, v) in gradient[j][..=d].iter_mut().zip(x) {
                        *g += delta * v;
                    }
                }
            }
            let mut largest = 0.0_f64;
            let momentum = iteration as f64 / (iteration + 3) as f64;
            for ((w, g), prev) in model.weights.iter_mut().zip(&gradient).zip(&mut previous) {
                for j in 0..=d {
                    let delta = g[j] / n;
                    let next = w[j] - delta * 2. / (d + 1) as f64;
                    w[j] = next + momentum * (next - prev[j]);
                    prev[j] = next;
                    largest = largest.max(delta.abs());
                }
            }
            if largest < 1e-7 {
                break;
            }
        }
        model.weights = previous;
        Ok(model)
    }
}
