use super::tr;
use serde::Deserialize;
use std::{collections::HashSet, path::PathBuf};
#[derive(Deserialize)]
struct Spec {
    name: String,
    rows: usize,
    seed: u32,
    columns: Vec<Column>,
}
#[derive(Deserialize)]
struct Column {
    name: String,
    #[serde(flatten)]
    distribution: Distribution,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Distribution {
    Id,
    Uniform {
        min: f64,
        max: f64,
    },
    Integer {
        min: i32,
        max: i32,
    },
    Binary {
        p: f64,
    },
    Normal {
        mean: f64,
        sd: f64,
    },
    Category {
        values: Vec<String>,
    },
    Linear {
        source: String,
        intercept: f64,
        slope: f64,
        sd: f64,
    },
}
fn safe(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 80
        && !s.trim_start().starts_with(['=', '+', '-', '@'])
        && !s.chars().any(char::is_control)
}
fn generate(raw: &str) -> Option<(String, Vec<u8>)> {
    use Distribution::*;
    let spec: Spec = serde_json::from_str(raw).ok()?;
    let mut seen = HashSet::new();
    if !(1..=10000).contains(&spec.rows)
        || !(1..=30).contains(&spec.columns.len())
        || !safe(&spec.name)
    {
        return None;
    }
    let mut output = csv::Writer::from_writer(Vec::new());
    let mut seed = u64::from(spec.seed);
    let mut random = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((seed >> 32) as f64 + 0.5) / 4294967296.
    };
    let normal =
        |r: &mut dyn FnMut() -> f64| (-2. * r().ln()).sqrt() * (std::f64::consts::TAU * r()).cos();
    let mut sources = vec![];
    for c in &spec.columns {
        if !safe(&c.name) || !seen.insert(c.name.trim().to_lowercase()) {
            return None;
        }
        let index = match &c.distribution {
            Linear { source, .. } => spec.columns[..sources.len()]
                .iter()
                .position(|v| &v.name == source && !matches!(v.distribution, Category { .. }))?,
            Category { values } if values.is_empty() || values.iter().any(|v| !safe(v)) => {
                return None;
            }
            _ => 0,
        };
        sources.push(index);
    }
    output
        .write_record(spec.columns.iter().map(|c| &c.name))
        .ok()?;
    let mut nums = vec![0.; spec.columns.len()];
    for row in 1..=spec.rows {
        for (i, c) in spec.columns.iter().enumerate() {
            let v = match &c.distribution {
                Id => row as f64,
                Uniform { min, max } if min < max => min + (max - min) * random(),
                Integer { min, max } if min <= max => {
                    *min as f64 + ((*max as f64 - *min as f64 + 1.) * random()).floor()
                }
                Binary { p } if (0.0..=1.0).contains(p) => f64::from(random() < *p),
                Normal { mean, sd } if *sd >= 0. => mean + sd * normal(&mut random),
                Linear {
                    intercept,
                    slope,
                    sd,
                    ..
                } if *sd >= 0. => intercept + slope * nums[sources[i]] + sd * normal(&mut random),
                Category { values } => {
                    output
                        .write_field(&values[(random() * values.len() as f64) as usize])
                        .ok()?;
                    continue;
                }
                _ => return None,
            };
            if !v.is_finite() || v.abs() > 1e15 {
                return None;
            }
            nums[i] = v;
            output.write_field(v.to_string()).ok()?;
        }
        output.write_record(None::<&str>).ok()?;
    }
    Some((spec.name, output.into_inner().ok()?))
}
pub(super) fn write(raw: &str) -> Result<(tempfile::TempDir, PathBuf), String> {
    let (name, bytes) = generate(raw).ok_or_else(|| {
        tr(
            "Revisa las columnas y los parámetros de simulación.",
            "Check the simulation columns and parameters.",
        )
        .to_owned()
    })?;
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let stem: String = name
        .chars()
        .filter(|v| v.is_alphanumeric() || *v == '_' || *v == '-')
        .collect();
    let path = dir
        .path()
        .join(format!("{}-{stem}.csv", tr("Simulada", "Synthetic")));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok((dir, path))
}
#[test]
fn repeatable() {
    let raw = r#"{"name":"test","rows":3,"seed":4,"columns":[{"name":"x","type":"id"},{"name":"y","type":"linear","source":"x","intercept":1,"slope":3,"sd":0}]}"#;
    assert_eq!(generate(raw).unwrap().1, b"x,y\n1,4\n2,7\n3,10\n");
    assert!(generate(&raw.replace(":3,", ":30000,")).is_none());
    assert!(generate(&raw.replace("test", "=foo")).is_none());
}
