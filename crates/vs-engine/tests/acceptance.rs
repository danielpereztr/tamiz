#[path = "../support/wait.rs"]
mod wait;

use std::sync::Arc;
use vs_contract::*;
use vs_engine::LocalEngine;
use wait::{receive, run};

#[test]
fn graph_and_diagnostics() {
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/scores.csv");
    assert!(matches!(
        run(&mut engine, 1, Command::Import { path: path.into() }),
        EventKind::Imported(Imported { rows: 5, .. })
    ));
    let mut request: Request =
        serde_json::from_str(include_str!("../../../contract/request.json")).unwrap();
    request.nodes.reverse();
    let expected = serde_json::from_str(include_str!("../../../contract/result.json")).unwrap();
    assert_eq!(
        run(&mut engine, 2, Command::Evaluate(request.clone())),
        EventKind::Completed(expected)
    );

    let preview = Request {
        target: "f".into(),
        ..request.clone()
    };
    let EventKind::Page(page) = run(
        &mut engine,
        3,
        Command::Preview {
            request: preview.clone(),
            offset: 0,
            limit: 2,
        },
    ) else {
        panic!("expected page");
    };
    assert_eq!(page.total, 3);
    assert_eq!(page.columns, ["id", "aciertos", "puntos"]);
    assert_eq!(
        page.rows,
        vec![
            Row {
                id: 2,
                cells: vec![Some(2.0), Some(2.0), Some(4.0)]
            },
            Row {
                id: 4,
                cells: vec![Some(4.0), Some(3.0), Some(6.0)]
            },
        ]
    );
    assert!(
        matches!(run(&mut engine, 4, Command::Preview { request: preview, offset: u64::MAX, limit: 2 }), EventKind::Page(page) if page.rows.is_empty())
    );
    let mut filter = request
        .nodes
        .iter_mut()
        .find(|node| node.id == "f")
        .unwrap();
    let Operation::Filter {
        expr: Expression::Ge { right, .. },
        ..
    } = &mut filter.operation
    else {
        unreachable!()
    };
    *right = Operand::Number { number: 10.0 };
    request.revision = 2;
    let expected = serde_json::from_str(include_str!("../../../contract/error.json")).unwrap();
    assert_eq!(
        run(&mut engine, 5, Command::Evaluate(request.clone())),
        EventKind::Failed(expected)
    );
    filter = request
        .nodes
        .iter_mut()
        .find(|node| node.id == "f")
        .unwrap();
    let Operation::Filter { input, .. } = &mut filter.operation else {
        unreachable!()
    };
    *input = "f".into();
    assert!(
        matches!(run(&mut engine, 6, Command::Evaluate(request)), EventKind::Failed(f) if f.error.code == "CYCLE")
    );
}

#[test]
fn bounded_pending_jobs_and_terminal_delivery() {
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let command = Command::Import {
        path: std::env::temp_dir().join(format!("vs-missing-{}", std::process::id())),
    };
    for id in 0..8 {
        engine.submit(id, command.clone()).unwrap();
        engine.cancel(id).unwrap();
        engine.cancel(id).unwrap();
    }
    assert_eq!(
        engine.submit(8, command.clone()),
        Err(EngineError::QueueFull)
    );
    for id in 0..8 {
        assert!(matches!(
            receive(&mut engine, id),
            EventKind::Cancelled | EventKind::Failed(_)
        ));
    }
    assert_eq!(engine.try_recv(), Ok(None));
    assert!(
        matches!(run(&mut engine, 8, command), EventKind::Failed(f) if f.error.code == "SOURCE_UNAVAILABLE")
    );
}

#[test]
fn summaries_match_r() {
    use Statistic::*;
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/aciertos.csv");
    assert!(matches!(
        run(&mut engine, 1, Command::Import { path: path.into() }),
        EventKind::Imported(_)
    ));
    let mut request: Request =
        serde_json::from_str(include_str!("../../../contract/request.json")).unwrap();
    request.nodes.truncate(1);
    request.nodes[0].operation = Operation::Source {
        dataset: "aciertos".into(),
    };
    request.target = "summary".into();
    let cases = [
        (CountValid, 10.0),
        (CountMissing, 2.0),
        (Sum, 35.0),
        (Min, 1.0),
        (Max, 6.0),
        (Range, 5.0),
        (Median, 3.5),
        (Percentile { percent: 90.0 }, 5.1),
        (Iqr, 2.5),
        (Variance { population: false }, 2.5),
        (StandardDeviation { population: false }, 2.5_f64.sqrt()),
        (Variance { population: true }, 2.25),
        (Quartiles, 3.5),
    ];
    for (index, (statistic, expected)) in cases.into_iter().enumerate() {
        request.nodes.truncate(1);
        request.revision = index as u64 + 1;
        request.nodes.insert(
            0,
            Node {
                id: request.target.clone(),
                operation: Operation::Summary {
                    input: "s".into(),
                    column: "aciertos".into(),
                    statistic,
                },
            },
        );
        let result = run(
            &mut engine,
            index as u64 + 2,
            Command::Evaluate(request.clone()),
        );
        let EventKind::Completed(completed) = result else {
            panic!("{result:?}");
        };
        let Some(Step::Summary {
            output,
            explanation,
            n: 10,
            missing: 2,
            ..
        }) = completed.steps.last()
        else {
            panic!("{completed:?}");
        };
        let actual = match output {
            SummaryOutput::Count { value } => *value as f64,
            SummaryOutput::Scalar { value } => *value,
            SummaryOutput::Quartiles { q1, median, q3 } => {
                assert_eq!((*q1, *q3), (2.25, 4.75));
                *median
            }
        };
        assert!(
            (actual - expected).abs() <= 1e-12,
            "{statistic:?}: {actual} != {expected}"
        );
        if statistic == Median {
            let Explanation::Type7 { points } = explanation else {
                panic!("{explanation:?}");
            };
            assert_eq!(
                points.as_slice(),
                &[OrderPoint {
                    lower_position: 5,
                    upper_position: 6,
                    lower_value: 3.0,
                    upper_value: 4.0,
                    weight: 0.5
                }]
            );
        }
        request.nodes.swap(0, 1);
    }
}

#[test]
fn arithmetic_domains_and_missing_predicates() {
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/scores.csv");
    assert!(matches!(
        run(&mut engine, 1, Command::Import { path: path.into() }),
        EventKind::Imported(_)
    ));
    let mut request: Request =
        serde_json::from_str(include_str!("../../../contract/request.json")).unwrap();
    request.nodes.truncate(3);
    request.target = "f".into();
    let column = |column: &str| Operand::Column {
        column: column.into(),
    };
    let number = |number| Operand::Number { number };
    request.nodes[1].operation = Operation::Derive {
        keep: None,
        input: "s".into(),
        name: "puntos".into(),
        expr: Expression::Arithmetic {
            operator: Arithmetic::Subtract,
            left: column("aciertos"),
            right: column("id"),
        },
    };
    request.nodes[2].operation = Operation::Filter {
        input: "d".into(),
        expr: Expression::Between {
            value: column("puntos"),
            lower: number(-1.0),
            upper: number(-1.0),
        },
    };
    assert!(
        matches!(run(&mut engine, 2, Command::Evaluate(request.clone())), EventKind::Completed(c) if matches!(c.steps.last(), Some(Step::Filter { rows: 2, excluded_false: 2, excluded_missing: 1, .. })))
    );
    request.nodes[2].operation = Operation::Filter {
        input: "d".into(),
        expr: Expression::IsMissing {
            value: column("puntos"),
        },
    };
    assert!(
        matches!(run(&mut engine, 3, Command::Evaluate(request.clone())), EventKind::Completed(c) if matches!(c.steps.last(), Some(Step::Filter { rows: 1, excluded_false: 4, excluded_missing: 0, .. })))
    );
    request.nodes[1].operation = Operation::Derive {
        keep: None,
        input: "s".into(),
        name: "puntos".into(),
        expr: Expression::Arithmetic {
            operator: Arithmetic::Divide,
            left: column("aciertos"),
            right: number(0.0),
        },
    };
    assert!(
        matches!(run(&mut engine, 4, Command::Evaluate(request)), EventKind::Failed(f) if f.error.code == "DIVISION_BY_ZERO" && f.error.details["row"] == 1)
    );
}

#[test]
fn regression_and_neural_predictions() {
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/modelos.csv");
    assert!(matches!(
        run(&mut engine, 1, Command::Import { path: path.into() }),
        EventKind::Imported(_)
    ));
    let mut request: Request =
        serde_json::from_str(include_str!("../../../contract/request.json")).unwrap();
    request.nodes.truncate(2);
    request.nodes[0].operation = Operation::Source {
        dataset: "modelos".into(),
    };
    request.target = "d".into();
    let neural = Arithmetic::Neural {
        hidden: 6,
        epochs: 150,
    };
    for (i, (operator, y)) in [
        (Arithmetic::Linear, "recta"),
        (neural, "curva"),
        (Arithmetic::Square, "curva"),
        (Arithmetic::Sqrt, "curva"),
    ]
    .into_iter()
    .enumerate()
    {
        request.nodes[1].operation = Operation::Derive {
            keep: None,
            input: "s".into(),
            name: "estimacion".into(),
            expr: Expression::Arithmetic {
                operator,
                left: Operand::Column {
                    column: "entrada".into(),
                },
                right: Operand::Column { column: y.into() },
            },
        };
        let event = run(
            &mut engine,
            2 + i as u64,
            Command::Evaluate(request.clone()),
        );
        if operator == Arithmetic::Sqrt {
            assert!(matches!(event,EventKind::Failed(f) if f.error.code == "DOMAIN_ERROR"));
            continue;
        }
        let EventKind::Completed(result) = event else {
            panic!("{event:?}");
        };
        if let Some(Step::Model { report, .. }) = result.steps.last() {
            assert_eq!((report.training, report.validation), (65, 16));
            if operator == Arithmetic::Linear {
                assert!((report.slope.unwrap() - 3.0).abs() < 1e-10);
                assert!((report.intercept.unwrap() - 2.0).abs() < 1e-10);
                assert!(report.rmse < 1e-10);
            } else {
                assert!(report.rmse < 0.3 * report.baseline_rmse, "{report:?}");
            }
            println!(
                "{operator:?} RMSE {} baseline {}",
                report.rmse, report.baseline_rmse
            );
        } else {
            assert_eq!(operator, Arithmetic::Square);
        }
        let EventKind::Page(page) = run(
            &mut engine,
            10 + i as u64,
            Command::Preview {
                request: request.clone(),
                offset: 0,
                limit: 81,
            },
        ) else {
            panic!()
        };
        assert_eq!(page.total, 81);
        if operator == Arithmetic::Square {
            assert_eq!(page.rows[0].cells[3], Some(16.0));
        }
    }
}

#[test]
fn multiple_models_and_validation() {
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/prediccion.csv");
    assert!(matches!(
        run(&mut engine, 1, Command::Import { path: path.into() }),
        EventKind::Imported(_)
    ));
    let mut request: Request =
        serde_json::from_str(include_str!("../../../contract/request.json")).unwrap();
    request.nodes.truncate(2);
    request.nodes[0].operation = Operation::Source {
        dataset: "prediccion".into(),
    };
    request.target = "d".into();
    for (i, (operator, target)) in [
        (Arithmetic::Linear, "nota"),
        (Arithmetic::Logistic { threshold: 50 }, "aprobado"),
        (
            Arithmetic::Deep {
                hidden: 8,
                second: 4,
                epochs: 150,
            },
            "curva",
        ),
        (Arithmetic::Logistic { threshold: 50 }, "nota"),
        (Arithmetic::Logistic { threshold: 0 }, "aprobado"),
    ]
    .into_iter()
    .enumerate()
    {
        request.nodes[1].operation = Operation::Derive {
            keep: None,
            input: "s".into(),
            name: "pred".into(),
            expr: Expression::Fit {
                link: None,
                inputs: vec!["horas".into(), "practicas".into()],
                target: target.into(),
                operator,
            },
        };
        let event = run(
            &mut engine,
            i as u64 + 2,
            Command::Evaluate(request.clone()),
        );
        if i == 3 {
            assert!(matches!(event,EventKind::Failed(f) if f.error.code=="BINARY_TARGET"));
            continue;
        }
        let EventKind::Completed(result) = event else {
            panic!("{event:?}")
        };
        let Step::Model { report, .. } = result.steps.last().unwrap() else {
            panic!()
        };
        println!(
            "{operator:?} RMSE {} baseline {} confusion {:?}",
            report.rmse, report.baseline_rmse, report.confusion
        );
        assert_eq!((report.training, report.validation), (128, 32));
        assert!(report.rmse < report.baseline_rmse);
        if i == 2 {
            let net = report.network.as_ref().unwrap();
            assert_eq!(
                net.layers.iter().map(Vec::len).collect::<Vec<_>>(),
                [8, 4, 1]
            );
            for (line, obs) in include_str!("../../../ejemplos/prediccion.csv")
                .lines()
                .skip(1)
                .zip(&report.observations)
            {
                let mut a: Vec<_> = line
                    .split(',')
                    .zip(&net.scaling)
                    .map(|(s, [m, sd])| (s.parse::<f64>().unwrap() - m) / sd)
                    .collect();
                for (i, layer) in net.layers.iter().enumerate() {
                    a = layer
                        .iter()
                        .map(|(ws, b)| {
                            let z = b + ws.iter().zip(&a).map(|(w, x)| w * x).sum::<f64>();
                            if i + 1 == net.layers.len() {
                                z
                            } else {
                                z.tanh()
                            }
                        })
                        .collect();
                }
                assert!((obs[0] - (net.output[0] + net.output[1] * a[0])).abs() < 1e-10);
            }
        }
        if i == 0 {
            assert!((report.intercept.unwrap() - 15.0).abs() < 1e-10);
            assert!((report.coefficients[0].1 - 4.0).abs() < 1e-10);
            assert!((report.coefficients[1].1 - 3.0).abs() < 1e-10);
        } else {
            assert!(report.history.len() > 1);
        }
        if let Some([[tn, fp], [fn_, tp]]) = report.confusion {
            assert_eq!(tn + fp + fn_ + tp, 32);
            if i == 4 {
                assert_eq!(tn + fn_, 0);
            }
        }
    }
}

#[test]
fn transformations_follow_filtered_order_and_preserve_missing() {
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/aciertos.csv");
    assert!(matches!(
        run(&mut engine, 1, Command::Import { path: path.into() }),
        EventKind::Imported(_)
    ));
    let mut req: Request =
        serde_json::from_str(include_str!("../../../contract/request.json")).unwrap();
    req.nodes.truncate(2);
    req.nodes[0].operation = Operation::Source {
        dataset: "aciertos".into(),
    };
    req.target = "d".into();
    for (i, operator) in [
        Arithmetic::Standardize,
        Arithmetic::Rank,
        Arithmetic::MovingAverage { window: 3 },
    ]
    .into_iter()
    .enumerate()
    {
        req.nodes[1].operation = Operation::Derive {
            keep: None,
            input: "s".into(),
            name: "resultado".into(),
            expr: Expression::Arithmetic {
                operator,
                left: Operand::Column {
                    column: "aciertos".into(),
                },
                right: Operand::Number { number: 1.0 },
            },
        };
        let EventKind::Page(p) = run(
            &mut engine,
            i as u64 + 2,
            Command::Preview {
                request: req.clone(),
                offset: 0,
                limit: 100,
            },
        ) else {
            panic!()
        };
        let values: Vec<_> = p.rows.iter().map(|r| r.cells[3]).collect();
        assert_eq!(values[2], None);
        match i {
            0 => assert!((values[0].unwrap() + 2.5 / 2.5_f64.sqrt()).abs() < 1e-12),
            1 => assert_eq!(
                (values[1], values[5], values[7]),
                (Some(2.5), Some(2.5), Some(10.0))
            ),
            _ => {
                assert!(values[..5].iter().all(Option::is_none));
                assert_eq!(values[5], Some(3.0));
            }
        }
    }
    req.nodes.insert(
        1,
        Node {
            id: "keep".into(),
            operation: Operation::Filter {
                input: "s".into(),
                expr: Expression::IsPresent {
                    value: Operand::Column {
                        column: "aciertos".into(),
                    },
                },
            },
        },
    );
    if let Operation::Derive { input, .. } = &mut req.nodes[2].operation {
        *input = "keep".into();
    }
    let EventKind::Page(p) = run(
        &mut engine,
        5,
        Command::Preview {
            request: req,
            offset: 0,
            limit: 10,
        },
    ) else {
        panic!()
    };
    assert_eq!((p.rows[2].id, p.rows[2].cells[3]), (4, Some(2.0)));
}

#[test]
fn project_uses_the_imported_snapshot_and_preserves_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let source = dir.path().join("private.csv");
    let path = dir.path().join("test.tamiz");
    std::fs::write(
        &source,
        "\"nota, final\"\r\n\r\n-0\r\n1.7976931348623157e308\r\n5e-324\r\n",
    )
    .unwrap();
    let EventKind::Imported(original) = run(
        &mut engine,
        1,
        Command::Import {
            path: source.clone(),
        },
    ) else {
        panic!()
    };
    std::fs::write(&source, "otra\n9\n").unwrap();
    let save = |path| Command::Save {
        path,
        dataset: original.dataset.clone(),
        header: "{}".into(),
    };
    assert_eq!(run(&mut engine, 2, save(path.clone())), EventKind::Saved);
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(
        run(
            &mut engine,
            3,
            Command::Save {
                dataset: "missing".into(),
                path: path.clone(),
                header: "{}".into()
            }
        ),
        EventKind::Failed(_)
    ));
    assert_eq!(before, std::fs::read(&path).unwrap());
    assert!(matches!(
        run(&mut engine, 4, save(source.clone())),
        EventKind::Failed(_)
    ));
    assert_eq!(std::fs::read_to_string(source).unwrap(), "otra\n9\n");
    let EventKind::Imported(reopened) = run(&mut engine, 5, Command::Import { path }) else {
        panic!()
    };
    assert_eq!(original.columns, reopened.columns);
    assert_eq!(reopened.rows, 4);
    let request = Request {
        version: VERSION,
        revision: 1,
        target: "s".into(),
        nodes: vec![Node {
            id: "s".into(),
            operation: Operation::Source {
                dataset: reopened.dataset,
            },
        }],
    };
    let EventKind::Page(p) = run(
        &mut engine,
        6,
        Command::Preview {
            request,
            offset: 0,
            limit: 10,
        },
    ) else {
        panic!()
    };
    assert_eq!(p.rows[0].cells[0], None);
    for (r, number) in p.rows[1..].iter().zip([-0.0, f64::MAX, f64::from_bits(1)]) {
        assert_eq!(r.cells[0].unwrap().to_bits(), number.to_bits());
    }
}

#[test]
fn variables_y_tablas() {
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pares.csv");
    std::fs::write(
        &path,
        "id,x,y,c\n1,2,4,0.1\n2,1,2,0.1\n3,,9,0.1\n4,2,4,\n5,3,6,\n",
    )
    .unwrap();
    let EventKind::Imported(d) = run(&mut engine, 1, Command::Import { path }) else {
        panic!()
    };
    let req = |operation| Request {
        version: VERSION,
        revision: 1,
        target: "a".into(),
        nodes: vec![
            Node {
                id: "s".into(),
                operation: Operation::Source {
                    dataset: d.dataset.clone(),
                },
            },
            Node {
                id: "a".into(),
                operation,
            },
        ],
    };
    let mut preview = |kind, names: &[&str]| {
        let request = req(Operation::Shape {
            input: "s".into(),
            kind,
            columns: names.iter().map(|s| s.to_string()).collect(),
        });
        let EventKind::Page(p) = run(
            &mut engine,
            2,
            Command::Preview {
                request,
                offset: 0,
                limit: 100,
            },
        ) else {
            panic!()
        };
        p
    };
    assert_eq!(preview(Shape::Select, &["y", "x"]).columns, ["y", "x"]);
    let long = preview(Shape::Long, &["x", "y"]);
    assert_eq!(long.total, 10);
    assert_eq!(long.columns, ["id", "c", "variable", "valor"]);
    assert_eq!(
        long.rows[0].cells,
        [Some(1.), Some(0.1), Some(1.), Some(2.)]
    );
    assert_eq!(
        long.rows[1].cells,
        [Some(1.), Some(0.1), Some(2.), Some(4.)]
    );
    assert_eq!(long.rows[4].cells, [Some(3.), Some(0.1), Some(1.), None]);
    for (kind, ids) in [
        (Shape::Sort, vec![2, 1, 4, 5, 3]),
        (Shape::Distinct, vec![1, 2, 3, 5]),
        (Shape::Complete, vec![1, 2, 4, 5]),
    ] {
        assert_eq!(
            preview(kind, &["x", "y"])
                .rows
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            ids
        );
    }
    for correlation in [false, true] {
        let request = req(Operation::Pair {
            input: "s".into(),
            x: "x".into(),
            y: "y".into(),
            correlation,
        });
        let EventKind::Completed(c) = run(&mut engine, 3, Command::Evaluate(request)) else {
            panic!()
        };
        let Some(Step::Pair {
            value,
            n: 4,
            missing: 1,
            ..
        }) = c.steps.last()
        else {
            panic!()
        };
        assert!((value - if correlation { 1. } else { 4. / 3. }).abs() < 1e-12);
    }
    let request = req(Operation::Pair {
        input: "s".into(),
        x: "c".into(),
        y: "y".into(),
        correlation: true,
    });
    assert!(
        matches!(run(&mut engine,4,Command::Evaluate(request)),EventKind::Failed(f) if f.error.code=="ZERO_VARIANCE")
    );
}

#[test]
fn exportar_nodos_y_recuperar_columnas() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("resultado.csv");
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let scores = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/scores.csv");
    assert!(matches!(
        run(
            &mut engine,
            1,
            Command::Import {
                path: scores.into()
            }
        ),
        EventKind::Imported(_)
    ));
    let mut req: Request =
        serde_json::from_str(include_str!("../../../contract/request.json")).unwrap();
    let export = |r: &Request| Command::Export {
        request: r.clone(),
        path: path.clone(),
    };
    assert_eq!(run(&mut engine, 2, export(&req)), EventKind::Saved);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "n,ausentes,media\n3,0,6\n"
    );
    let shape = |id: &str, input: &str, kind, cols: &[&str]| Node {
        id: id.into(),
        operation: Operation::Shape {
            input: input.into(),
            kind,
            columns: cols.iter().map(|s| s.to_string()).collect(),
        },
    };
    req.nodes
        .push(shape("pick", "f", Shape::Select, &["puntos"]));
    req.nodes
        .push(shape("out", "pick", Shape::Assemble, &["puntos", "id"]));
    req.target = "out".into();
    assert_eq!(run(&mut engine, 3, export(&req)), EventKind::Saved);
    let esperado = "puntos,id\n4,2\n6,4\n8,5\n";
    assert_eq!(std::fs::read_to_string(&path).unwrap(), esperado);
    req.nodes.pop();
    req.nodes
        .push(shape("expanded", "pick", Shape::Long, &["puntos"]));
    req.nodes
        .push(shape("out", "expanded", Shape::Assemble, &["valor", "id"]));
    assert!(
        matches!(run(&mut engine,4,export(&req)),EventKind::Failed(f) if f.error.code=="UNKNOWN_COLUMN")
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), esperado);
}

#[test]
fn mixed_labels_survive_sort_export_and_project() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("original.csv");
    std::fs::write(&path, "geo,code,n\nZürich,001,3\n\"A, B\",B,4\n,002,5\n").unwrap();
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let EventKind::Imported(d) = run(&mut engine, 1, Command::Import { path }) else {
        panic!()
    };
    let path = dir.path().join("mixed.tamiz");
    assert_eq!(
        run(
            &mut engine,
            2,
            Command::Save {
                dataset: d.dataset.clone(),
                path: path.clone(),
                header: "{}".into()
            }
        ),
        EventKind::Saved
    );
    let EventKind::Imported(d2) = run(&mut engine, 3, Command::Import { path }) else {
        panic!()
    };
    assert_eq!(d2.columns, d.columns);
    let req = |operation| Request {
        version: VERSION,
        revision: 1,
        target: "a".into(),
        nodes: vec![
            Node {
                id: "s".into(),
                operation: Operation::Source {
                    dataset: d2.dataset.clone(),
                },
            },
            Node {
                id: "a".into(),
                operation,
            },
        ],
    };
    let request = req(Operation::Shape {
        input: "s".into(),
        kind: Shape::Sort,
        columns: vec!["geo".into()],
    });
    let path = dir.path().join("result.csv");
    assert_eq!(
        run(
            &mut engine,
            4,
            Command::Export {
                request,
                path: path.clone()
            }
        ),
        EventKind::Saved
    );
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        "geo,code,n\n\"A, B\",B,4\nZürich,001,3\n,002,5\n"
    );
    let request = req(Operation::Mean {
        input: "s".into(),
        column: "geo".into(),
        missing: Missing::Omit,
    });
    assert!(
        matches!(run(&mut engine,5,Command::Evaluate(request)),EventKind::Failed(f) if f.error.code=="NON_NUMERIC")
    );
    let request = req(Operation::Shape {
        input: "s".into(),
        kind: Shape::Long,
        columns: vec!["n".into()],
    });
    let EventKind::Page(p) = run(
        &mut engine,
        6,
        Command::Preview {
            request,
            offset: 0,
            limit: 10,
        },
    ) else {
        panic!()
    };
    assert_eq!(p.label(&p.rows[0], 0), Some("Zürich"));
    assert_eq!(p.label(&p.rows[0], 1), Some("001"));
    assert_eq!(p.label(&p.rows[2], 0), None);
}

#[test]
fn modelos_con_solucion_conocida() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("clases.csv");
    std::fs::write(
        &path,
        format!(
            "x,y,grupo\n{}",
            "-1,1,Bajo\n0,3,Medio\n1,5,Alto\n".repeat(10)
        ),
    )
    .unwrap();
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let EventKind::Imported(d) = run(&mut engine, 1, Command::Import { path }) else {
        panic!()
    };
    for (i, (operator, target)) in [
        (Arithmetic::Ridge { lambda: 24 }, "y"),
        (Arithmetic::Neighbors { k: 1 }, "y"),
        (Arithmetic::Multinomial, "grupo"),
        (Arithmetic::Neighbors { k: 25 }, "y"),
        (Arithmetic::Multinomial, "y"),
    ]
    .into_iter()
    .enumerate()
    {
        let req = Request {
            version: VERSION,
            revision: 1,
            target: "m".into(),
            nodes: vec![
                Node {
                    id: "s".into(),
                    operation: Operation::Source {
                        dataset: d.dataset.clone(),
                    },
                },
                Node {
                    id: "m".into(),
                    operation: Operation::Derive {
                        keep: None,
                        input: "s".into(),
                        name: "pred".into(),
                        expr: Expression::Fit {
                            inputs: vec!["x".into()],
                            operator,
                            target: target.into(),
                            link: None,
                        },
                    },
                },
            ],
        };
        let event = run(&mut engine, i as u64 + 2, Command::Evaluate(req));
        if i == 3 {
            assert!(matches!(event,EventKind::Failed(f) if f.error.code=="NEIGHBORS_K"));
            continue;
        }
        let EventKind::Completed(res) = event else {
            panic!("{event:?}")
        };
        let Step::Model { report: r, .. } = res.steps.last().unwrap() else {
            panic!()
        };
        assert_eq!((r.training, r.validation), (24, 6));
        match operator {
            Arithmetic::Ridge { .. } => {
                assert!((r.coefficients[0].1 - 1.).abs() < 1e-10);
                assert!((r.intercept.unwrap() - 3.).abs() < 1e-10);
                assert!(r.fit.is_none());
            }
            Arithmetic::Neighbors { .. } => assert!(r.rmse < 1e-12),
            Arithmetic::Multinomial => {
                let m = r.multiclass.as_ref().unwrap();
                assert_eq!(m.counts, vec![vec![2, 0, 0], vec![0, 2, 0], vec![0, 0, 2]]);
                assert_eq!(m.accuracy, 1.);
                assert!(m.log_loss > 0. && m.log_loss < 0.05);
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn linear_twenty_predictors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wide.csv");
    let inputs: Vec<_> = (0..20).map(|i| format!("x{i}")).collect();
    let mut csv = format!("{},y\n", inputs.join(","));
    for i in 0..100 {
        let mut y = 5;
        for j in 0..20 {
            let x = i32::from(i % 23 == j);
            y += x * (j + 1);
            csv.push_str(&format!("{x},"));
        }
        csv.push_str(&format!("{y}\n"));
    }
    std::fs::write(&path, csv).unwrap();
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    assert!(matches!(
        run(&mut engine, 1, Command::Import { path }),
        EventKind::Imported(_)
    ));
    let request = Request {
        version: VERSION,
        revision: 1,
        target: "m".into(),
        nodes: vec![
            Node {
                id: "s".into(),
                operation: Operation::Source {
                    dataset: "wide".into(),
                },
            },
            Node {
                id: "m".into(),
                operation: Operation::Derive {
                    keep: None,
                    input: "s".into(),
                    name: "pred".into(),
                    expr: Expression::Fit {
                        inputs,
                        target: "y".into(),
                        operator: Arithmetic::Linear,
                        link: None,
                    },
                },
            },
        ],
    };
    let event = run(&mut engine, 2, Command::Evaluate(request));
    let EventKind::Completed(result) = event else {
        panic!("{event:?}")
    };
    let Some(Step::Model { report, .. }) = result.steps.last() else {
        panic!()
    };
    assert_eq!(report.coefficients.len(), 20);
    assert!((report.intercept.unwrap() - 5.).abs() < 1e-10);
    for (j, (_, b)) in report.coefficients.iter().enumerate() {
        assert!((b - (j + 1) as f64).abs() < 1e-10);
    }
    assert_eq!(report.fit.as_ref().unwrap().adjusted, Some(1.));
}

#[test]
fn hypothesis_against_r() {
    use TestKind::*;
    let mut engine = LocalEngine::new(Arc::new(|| {})).unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/contrastes.csv");
    let EventKind::Imported(d) = run(&mut engine, 1, Command::Import { path: path.into() }) else {
        panic!()
    };
    let reference = include_str!("../../../contract/hypotheses.tsv");
    assert_eq!(reference.lines().count(), 43);
    for (i, line) in reference.lines().enumerate() {
        let fields: Vec<_> = line.split_whitespace().collect();
        let kind: TestKind = serde_json::from_value(serde_json::json!(fields[0])).unwrap();
        let tail = match fields[1] {
            "less" => Tail::Less,
            "greater" => Tail::Greater,
            _ => Tail::Both,
        };
        let x = if matches!(kind, Binomial | Proportions | Fisher | ChiSquare | McNemar) {
            "exito"
        } else {
            "antes"
        };
        let y = if kind.grouped() || kind.categorical() {
            "grupo"
        } else if kind == McNemar {
            "control"
        } else {
            "despues"
        };
        let null = match kind {
            OneT | Variance => 5.,
            Binomial => 0.4,
            VarianceRatio => 1.,
            _ => 0.,
        };
        let test = Hypothesis {
            kind,
            x: x.into(),
            y: y.into(),
            tail,
            null,
            alpha: 0.05,
        };
        let request = Request {
            version: VERSION,
            revision: i as u64 + 1,
            target: "a".into(),
            nodes: vec![
                Node {
                    id: "s".into(),
                    operation: Operation::Source {
                        dataset: d.dataset.clone(),
                    },
                },
                Node {
                    id: "a".into(),
                    operation: Operation::Test {
                        input: "s".into(),
                        test,
                    },
                },
            ],
        };
        let result = run(
            &mut engine,
            i as u64 + 2,
            Command::Evaluate(request.clone()),
        );
        let EventKind::Completed(c) = result else {
            panic!("{line} {result:?}")
        };
        let Some(Step::Test { report, .. }) = c.steps.last() else {
            panic!()
        };
        assert!(
            (report.p - fields[2].parse::<f64>().unwrap()).abs() < 1e-10,
            "{line} {report:?}"
        );
        if tail == Tail::Both {
            let bounds = match kind {
                Welch => Some([-6.77422895849755, -1.416247231978643]),
                Pearson => Some([0.4661822384024422, 0.9407775227511725]),
                VarianceRatio => Some([0.09211008814183357, 3.8483082977378005]),
                Binomial => Some([0.2513454822703035, 0.807767558198712]),
                _ => None,
            };
            if let Some(expected) = bounds {
                for (v, w) in report.interval.unwrap().into_iter().zip(expected) {
                    assert!((v - w).abs() < 1e-8, "{line} {v} {w}");
                }
            }
            if kind == Welch {
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("welch.csv");
                assert!(matches!(
                    run(
                        &mut engine,
                        1000,
                        Command::Export {
                            request,
                            path: path.clone()
                        }
                    ),
                    EventKind::Saved
                ));
                let mut csv = csv::Reader::from_path(path).unwrap();
                let p = csv
                    .headers()
                    .unwrap()
                    .iter()
                    .position(|v| v == "p")
                    .unwrap();
                assert_eq!(
                    csv.records().next().unwrap().unwrap()[p]
                        .parse::<f64>()
                        .unwrap(),
                    report.p
                );
            }
        }
    }
}
