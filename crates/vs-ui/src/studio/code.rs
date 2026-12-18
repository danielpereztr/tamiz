use super::tr;
use crate::documento::{Documento, Medida, Operacion as Op, Operando};
use vs_contract::{self as c, Arithmetic as A, Comparison as C};
pub(super) const GUIDE: &str = "One command per line, up to 24. Use exact column names (backticks for spaces). select(x,y), filter(x >= 3), filter(group == 'A'), z <- log(x) or sqrt, abs, scale, rank, square. Summaries quartiles(x), count_missing(x), count_valid(x), mean(x), median(x), sd(x), var(x), sum(x), min(x), max(x), cor(x,y), cov(x,y). Right-censored survival (nonnegative time, numeric event 1=event 0=censored): km(time,event), logrank(time,event,group) for two groups, cox(time,event,x,z) with 1-12 numeric covariates. Models lm(y ~ x + z), logit(y ~ x), neural(y ~ x), ridge(y ~ x), knn(y ~ x), multinom(y ~ x). Tests t.test(x), t.test(x, mu=5), t.test(x ~ group), paired(x,y), anova(x ~ group), chisq(x,y), fisher(x,y), spearman(x,y). Transforms feed subsequent steps. Analyses branch off the last table.";
pub(crate) struct Plan {
    pub doc: Documento,
    pub ids: Vec<String>,
}
pub(crate) fn plan(doc: &Documento, base: &str, src: &str) -> Result<Plan, String> {
    let mut doc = doc.clone();
    let mut input = base.to_owned();
    let mut ids = Vec::new();
    if src.len() > 8192 {
        return Err(tr("Código demasiado largo", "Code too long").into());
    }
    for (i, line) in src.lines().enumerate() {
        let line = line.trim().trim_end_matches(';');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if ids.len() >= 24 {
            return Err(tr("Máximo 24 pasos", "At most 24 steps").into());
        }
        let op = parse(&doc, &input, line)
            .map_err(|why| format!("{} {} · {why}", tr("Línea", "Line"), i + 1))?;
        let chain = matches!(
            &op,
            Op::Tabla { .. } | Op::Filtrar { .. } | Op::Categoria { .. }
        ) || matches!(&op,Op::Calcular{operador,..} if !operador.is_model());
        let mut parent = input.clone();
        if (matches!(op, Op::Supervivencia(_))
            || matches!(&op,Op::Calcular{operador,..} if operador.is_model()))
            && !matches!(
                doc.paso(&input).map(|p| &p.op),
                Some(
                    Op::Tabla {
                        modo: c::Shape::Select | c::Shape::Assemble,
                        ..
                    } | Op::Calcular { .. }
                )
            )
        {
            let mut used = op.columnas_usadas();
            if matches!(op, Op::Calcular { .. }) {
                used.pop();
            } // The final name is the prediction output.
            let columnas = used.into_iter().map(str::to_owned).collect();
            parent = doc
                .agregar(
                    &input,
                    Op::Tabla {
                        modo: c::Shape::Select,
                        columnas,
                    },
                )
                .map_err(|_| tr("Selecciona una tabla", "Select a table"))?;
            ids.push(parent.clone());
            if ids.len() >= 24 {
                return Err(tr("Máximo 24 pasos", "At most 24 steps").into());
            }
        }
        let id = doc
            .agregar(&parent, op)
            .map_err(|_| tr("Selecciona una tabla", "Select a table"))?;
        if chain {
            input = id.clone();
        }
        ids.push(id);
    }
    if ids.is_empty() {
        return Err(tr("Escribe una operación", "Enter an operation").into());
    }
    Ok(Plan { doc, ids })
}
fn clean(s: &str) -> &str {
    s.trim().trim_matches('`')
}
fn parse(doc: &Documento, id: &str, line: &str) -> Result<Op, String> {
    let bad = tr(
        "Revisa la sintaxis y los ejemplos",
        "Check syntax and examples",
    );
    let (out, call) = line
        .split_once("<-")
        .map_or((None, line), |(l, r)| (Some(clean(l)), r));
    let (name, args) = call
        .trim()
        .strip_suffix(')')
        .and_then(|v| v.split_once('('))
        .ok_or(bad)?;
    let args = args.trim();
    let cols = doc.columnas_salida(id);
    let nums = doc.numericas(id);
    let column = |s: &str, num: bool| -> Result<String, String> {
        let s = clean(s).to_owned();
        if !cols.contains(&s) {
            Err(format!("{} «{s}»", tr("No existe", "Unknown column")))
        } else if num && !nums.contains(&s) {
            Err(format!(
                "{} «{s}»",
                tr("Se esperaba un número en", "Expected numeric column")
            ))
        } else {
            Ok(s)
        }
    };
    let number = |s: &str| {
        s.trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or(bad)
    };
    let name = name.trim();
    if let Some(out) = out {
        if out.is_empty() || out.len() > 96 || cols.iter().any(|c| c == out) {
            return Err(tr("Usa un nombre nuevo", "Choose a new name").into());
        }
        let operador = match name {
            "log" => A::Log,
            "sqrt" => A::Sqrt,
            "abs" => A::Abs,
            "scale" => A::Standardize,
            "rank" => A::Rank,
            "square" => A::Square,
            _ => return Err(bad.into()),
        };
        return Ok(Op::Calcular {
            columna: column(args, true)?,
            operador,
            nombre: out.into(),
            operando: Operando::Numero(1.),
        });
    }
    if name == "filter" {
        for (symbol, cmp) in [
            (">=", C::Ge),
            ("<=", C::Le),
            ("==", C::Eq),
            ("!=", C::Ne),
            (">", C::Gt),
            ("<", C::Lt),
        ] {
            if let Some((x, value)) = args.split_once(symbol) {
                let value = value.trim();
                if cmp == C::Eq
                    && let Some(s) = value.strip_prefix('\'').and_then(|s| s.strip_suffix('\''))
                {
                    return Ok(Op::Categoria {
                        columna: column(x, false)?,
                        valor: s.into(),
                    });
                }
                return Ok(Op::Filtrar {
                    columna: column(x, true)?,
                    condicion: c::Condicion::Comparar(cmp, number(value)?),
                });
            }
        }
        return Err(bad.into());
    }
    if name == "select" {
        let columnas = args
            .split(',')
            .map(|s| column(s, false))
            .collect::<Result<Vec<_>, _>>()?;
        if columnas
            .iter()
            .enumerate()
            .any(|(i, x)| columnas[..i].contains(x))
        {
            return Err(bad.into());
        }
        return Ok(Op::Tabla {
            modo: c::Shape::Select,
            columnas,
        });
    }
    let metric = match name {
        "sd" => "standard_deviation",
        "var" => "variance",
        v => v,
    };
    if let Some(medida) = Medida::desde_id(metric) {
        return Ok(Op::Resumir {
            columna: column(args, !matches!(metric, "count_missing" | "count_valid"))?,
            medida,
        });
    }
    if matches!(name, "km" | "logrank" | "cox") {
        let mut v = args
            .split(',')
            .enumerate()
            .map(|(i, x)| column(x, i < 2 || name == "cox"))
            .collect::<Result<Vec<_>, _>>()?;
        if v.iter().enumerate().any(|(i, x)| v[..i].contains(x)) {
            return Err(bad.into());
        }
        let method = match (name, v.len()) {
            ("km", 2) => c::SurvivalMethod::KaplanMeier,
            ("logrank", 3) => c::SurvivalMethod::LogRank(v.pop().unwrap()),
            ("cox", 3..=14) => c::SurvivalMethod::Cox(v.split_off(2)),
            _ => return Err(bad.into()),
        };
        return Ok(Op::Supervivencia(c::Survival {
            time: v.remove(0),
            event: v.remove(0),
            method,
        }));
    }
    if let Some((y, xs)) = args.split_once('~') {
        let operador = match name {
            "lm" => A::Linear,
            "logit" => A::Logistic { threshold: 50 },
            "neural" => A::Neural {
                hidden: 6,
                epochs: 150,
            },
            "ridge" => A::Ridge { lambda: 1 },
            "knn" => A::Neighbors { k: 5 },
            "multinom" => A::Multinomial,
            "anova" | "t.test" => {
                return Ok(test(
                    if name == "anova" {
                        c::TestKind::Anova
                    } else {
                        c::TestKind::Welch
                    },
                    column(y, true)?,
                    column(xs, false)?,
                    0.,
                ));
            }
            _ => return Err(bad.into()),
        };
        let objetivo = column(y, operador != A::Multinomial)?;
        let mut inputs = Vec::new();
        for x in xs.split('+') {
            let x = column(x, true)?;
            if x == objetivo || inputs.contains(&x) {
                return Err(tr("Variable repetida", "Duplicate variable").into());
            }
            inputs.push(x)
        }
        if inputs.len() > 12 && !matches!(operador, A::Linear | A::Ridge { .. }) {
            return Err(bad.into());
        }
        return Ok(Op::Calcular {
            nombre: doc.nombre_libre(id, operador.output_name()),
            columna: inputs.remove(0),
            operador,
            operando: Operando::Modelo {
                objetivo,
                extras: inputs,
                enlace: None,
            },
        });
    }
    if name == "t.test" {
        let (x, mu) = if let Some((x, mu)) = args.split_once(',') {
            (
                x,
                number(
                    mu.trim()
                        .strip_prefix("mu")
                        .and_then(|s| s.trim().strip_prefix('='))
                        .ok_or(bad)?,
                )?,
            )
        } else {
            (args, 0.)
        };
        return Ok(test(c::TestKind::OneT, column(x, true)?, String::new(), mu));
    }
    let (x, y) = args.split_once(',').ok_or(bad)?;
    let numeric = !matches!(name, "fisher" | "chisq");
    let (x, y) = (column(x, numeric)?, column(y, numeric)?);
    let kind = match name {
        "cor" | "cov" => {
            return Ok(Op::Par {
                x,
                y,
                pearson: name == "cor",
            });
        }
        "fisher" => c::TestKind::Fisher,
        "chisq" => c::TestKind::ChiSquare,
        "paired" => c::TestKind::PairedT,
        "spearman" => c::TestKind::Spearman,
        _ => return Err(bad.into()),
    };
    Ok(test(kind, x, y, 0.))
}
fn test(kind: c::TestKind, x: String, y: String, null: f64) -> Op {
    Op::Contraste(c::Hypothesis {
        kind,
        x,
        y,
        null,
        tail: c::Tail::Both,
        alpha: 0.05,
    })
}
