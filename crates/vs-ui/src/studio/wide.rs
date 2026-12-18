use super::tr;
use statrs::distribution::{Discrete, Hypergeometric};
use vs_contract::Page;

// Patients may occur in multiple rows. Each event gets its own 2x2 table.
fn fisher(a: u64, b: u64, n: u64, m: u64) -> f64 {
    let k = a + b;
    let dist = Hypergeometric::new(n + m, n, k).unwrap();
    let observed = dist.ln_pmf(a);
    (k.saturating_sub(m)..=k.min(n))
        .map(|x| dist.ln_pmf(x))
        .filter(|&p| p <= observed + 1e-7)
        .map(f64::exp)
        .sum::<f64>()
        .min(1.)
}
pub(super) fn compare(page: &Page, body: &str) -> Result<String, String> {
    let fail = tr(
        "Selecciona la tabla completa con una fila por evento. Confirma los recuentos de pacientes y el tamaño de cada grupo.",
        "Select the complete table with one row per event. Confirm patient counts and group sizes.",
    );
    let [label, left, right, n, m]: [String; 5] = serde_json::from_str(body).map_err(|_| fail)?;
    let index = |name: &str| page.columns.iter().position(|v| v == name).ok_or(fail);
    let (label, x, y) = (index(&label)?, index(&left)?, index(&right)?);
    let size = |s: String| {
        s.parse::<u64>()
            .ok()
            .filter(|v| (1..=1000000).contains(v))
            .ok_or(fail)
    };
    let (n, m) = (size(n)?, size(m)?);
    if x == y
        || !page.categories.contains_key(&label)
        || page.categories.contains_key(&x)
        || page.categories.contains_key(&y)
        || page.rows.is_empty()
        || page.rows.len() as u64 != page.total
    {
        return Err(fail.into());
    }
    let mut rows = Vec::new();
    let mut work = 0;
    for row in &page.rows {
        let name = page.label(row, label).ok_or(fail)?;
        let count = |i: usize, total: u64| {
            row.cells[i]
                .filter(|v| v.fract() == 0. && *v >= 0. && *v <= total as f64)
                .map(|v| v as u64)
                .ok_or(fail)
        };
        let (a, b) = (count(x, n)?, count(y, m)?);
        work += (a + b).min(n).min(m) + 1;
        if work > 200000 || rows.iter().any(|(s, _, _, _)| *s == name) {
            return Err(fail.into());
        }
        rows.push((name, a, b, fisher(a, b, n, m)));
    }
    rows.sort_by(|a, b| a.3.total_cmp(&b.3));
    let mut answer = format!(
        "Fisher · {left} (n={n}) / {right} (n={m})\n{}",
        tr(
            "Pacientes afectados por evento · ajuste de Holm",
            "Patients affected per event · Holm correction"
        )
    );
    let mut adjusted = 0f64;
    for (i, (name, a, b, p)) in rows.iter().enumerate() {
        adjusted = adjusted.max(p * (rows.len() - i) as f64).min(1.);
        let ra = *a as f64 / n as f64;
        let rb = *b as f64 / m as f64;
        let diff = 100. * (ra - rb);
        let relative = if rb > 0. {
            format!(" · RR {:.3}", ra / rb)
        } else {
            String::new()
        };
        let star = if adjusted < 0.05 { " *" } else { "" };
        answer.push_str(&format!(
            "\n{name} · {a}/{n} vs {b}/{m} · {diff:+.2} pp{relative}\np = {p:.4e} · Holm = {adjusted:.4e}{star}"
        ));
    }
    answer.push_str(tr(
        "\n* Diferencia significativa tras el ajuste (α = 0,05).",
        "\n* Significant after adjustment (α = 0.05).",
    ));
    Ok(answer)
}
#[test]
fn exact_counts() {
    assert!((fisher(1, 11, 10, 14) - 0.00275945618522008).abs() < 1e-10);
    assert!((fisher(0, 0, 10, 14) - 1.).abs() < 1e-10);
}
