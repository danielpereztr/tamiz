use crate::{app::App, sesion::EstadoPaso, tema, textos::ingles};
use eframe::egui::{self, Ui};
use vs_contract::{
    Hypothesis, Step, Tail,
    TestKind::{self, *},
};

fn lang(es: &'static str, en: &'static str) -> &'static str {
    if ingles() { en } else { es }
}
pub fn nombre(k: TestKind) -> &'static str {
    match k {
        OneT => lang("t de una muestra", "One-sample t"),
        PairedT => lang("t pareada", "Paired t"),
        Student => lang("t de Student · dos grupos", "Pooled two-sample t"),
        Welch => "t · Welch",
        Anova => lang("ANOVA de un factor", "One-way ANOVA"),
        Binomial => lang("Binomial exacta", "Exact binomial"),
        Proportions => lang("Dos proporciones", "Two proportions"),
        ChiSquare => lang("χ² de independencia", "χ² independence"),
        Fisher => lang("Exacta de Fisher", "Fisher’s exact test"),
        McNemar => "McNemar",
        Pearson => "Pearson · r",
        Spearman => "Spearman · ρ",
        Wilcoxon => lang("Wilcoxon pareado", "Wilcoxon signed-rank"),
        MannWhitney => "Mann–Whitney",
        KruskalWallis => "Kruskal–Wallis",
        Variance => lang("χ² de una varianza", "One variance · χ²"),
        VarianceRatio => lang("F de dos varianzas", "Two variances · F"),
    }
}
pub fn error(code: &str) -> &'static str {
    match code {
        "TEST_GROUPS" => lang(
            "Revisa los grupos. Se necesitan dos niveles distintos por factor, o de 2 a 128 para ANOVA, Kruskal y χ².",
            "Check groups. Use two levels per factor, or 2–128 for ANOVA, Kruskal and χ².",
        ),
        "TEST_BINARY" => lang(
            "Codifica el resultado con 1 para éxito y 0 para el resto.",
            "Code successes as 1 and other outcomes as 0.",
        ),
        "TEST_SETTINGS" => lang(
            "Elige variables distintas. La probabilidad debe estar entre 0 y 1 y las varianzas deben ser positivas.",
            "Choose distinct variables. Use a probability strictly between 0 and 1 and positive variances.",
        ),
        _ => lang(
            "Faltan observaciones o variación. Revisa los grupos, las diferencias y los valores ausentes.",
            "Insufficient observations or variation. Check groups, differences and missing data.",
        ),
    }
}
pub fn p(value: f64) -> String {
    let s = if value < 0.0001 {
        "p < 0.0001".into()
    } else if [0.01, 0.05, 0.1]
        .iter()
        .any(|a| value != *a && (value - a).abs() < 0.00005)
    {
        format!("p = {value:.7}")
    } else {
        format!("p = {value:.4}")
    };
    if ingles() { s } else { s.replace('.', ",") }
}
pub fn target(k: TestKind) -> &'static str {
    match k {
        OneT => lang("Media", "Mean"),
        PairedT | Student | Welch => lang("Diferencia de medias", "Mean difference"),
        Variance => lang("Varianza", "Variance"),
        VarianceRatio => lang("Razón de varianzas", "Variance ratio"),
        Binomial => lang("Proporción", "Proportion"),
        Proportions | McNemar => lang("Diferencia de proporciones", "Proportion difference"),
        Fisher => "OR",
        ChiSquare => "V · Cramér",
        Pearson => "r",
        Spearman => "ρ",
        Anova => "η²",
        MannWhitney => "P(X₁ > X₂) + ½ P(X₁ = X₂)",
        Wilcoxon => lang("Centro de X − Y", "Center of X − Y"),
        KruskalWallis => "H",
    }
}
fn relation(q: &Hypothesis) -> String {
    let sign = match q.tail {
        Tail::Both => "≠",
        Tail::Less => "<",
        Tail::Greater => ">",
    };
    match q.kind {
        Anova => lang("H₀ · Medias iguales", "H₀ · Equal means").into(),
        KruskalWallis => lang("H₀ · Distribuciones iguales", "H₀ · Equal distributions").into(),
        ChiSquare => lang("H₀ · Independencia", "H₀ · Independence").into(),
        _ => {
            let reference = match q.kind {
                Fisher => 1.,
                MannWhitney => 0.5,
                _ => q.null,
            };
            format!(
                "H₁ · {} {sign} {}",
                target(q.kind),
                crate::formato::Formato::default().numero(reference)
            )
        }
    }
}
pub fn descripcion(q: &Hypothesis) -> String {
    let vars = if q.kind.single() {
        q.x.clone()
    } else {
        format!("{} · {}", q.x, q.y)
    };
    format!("{} · {}", vars, relation(q))
}
pub fn formula(k: TestKind) -> &'static str {
    match k {
        OneT => "t = (mean(X) − μ₀) / (s / √n)",
        PairedT => "D = X − Y · t = (mean(D) − δ₀) / (sD / √n)",
        Welch => "t = (mean(A) − mean(B) − δ₀) / √(sA²/nA + sB²/nB)",
        Student => "t = (mean(A) − mean(B) − δ₀) / (sp √(1/nA + 1/nB))",
        Anova => lang(
            "F = variación media entre grupos / variación media interna",
            "F = between-group mean square / within-group mean square",
        ),
        Binomial => "P(K = k) = C(n,k) p₀^k (1 − p₀)^(n − k)",
        Proportions => "z = (pA − pB) / √(p(1 − p)(1/nA + 1/nB))",
        ChiSquare => "χ² = Σ (O − E)² / E",
        Fisher => "P(a) = C(a+b,a) C(c+d,c) / C(n,a+c)",
        McNemar => "χ² = (b − c)² / (b + c)",
        Pearson => "r = cov(X,Y) / (sX sY)",
        Spearman => "ρ = cor(rank(X), rank(Y))",
        MannWhitney => "U = Σ rank(A) − nA(nA + 1)/2",
        Wilcoxon => "D = X − Y − δ₀ · V = Σ rank(|D|) [D > 0]",
        KruskalWallis => lang(
            "H = 12 Σ ni (rango medio i − (n+1)/2)² / (n(n+1)), ajustado por empates",
            "H = 12 Σ ni (mean rank i − (n+1)/2)² / (n(n+1)), adjusted for ties",
        ),
        Variance => "χ² = (n − 1) s² / σ₀²",
        VarianceRatio => "F = (sA² / sB²) / R₀",
    }
}
pub fn help(k: TestKind) -> &'static str {
    match k {
        OneT => lang(
            "Una medición por persona. Para muestras pequeñas, comprueba la normalidad.",
            "One measurement per person. Check normality for small samples.",
        ),
        PairedT => lang(
            "X − Y en cada fila. Comprueba que las diferencias sean aproximadamente normales.",
            "X − Y within each row. Check that differences are approximately normal.",
        ),
        Welch => lang(
            "Dos grupos independientes. Admite varianzas distintas.",
            "Two independent groups. Allows unequal variances.",
        ),
        Anova | Student => lang(
            "Grupos independientes, residuos normales y varianzas similares.",
            "Independent groups, normal residuals and similar variances.",
        ),
        Binomial => lang(
            "Ensayos independientes. 1 es éxito y 0 es fracaso.",
            "Independent trials. 1 is success and 0 is failure.",
        ),
        Proportions => lang(
            "Resultado 0/1 por grupo independiente. Prueba z sin corrección.",
            "Binary 0/1 outcome by independent group. Uncorrected z test.",
        ),
        ChiSquare => lang(
            "Dos variables categóricas por fila independiente. Sin corrección de continuidad.",
            "Two categorical variables per independent row. No continuity correction.",
        ),
        Fisher => lang(
            "Tabla 2 × 2. OR es la razón de momios. a es el recuento de la esquina superior izquierda.",
            "2 × 2 table. OR is the odds ratio for the first categories. a is their joint count.",
        ),
        McNemar => lang(
            "Dos respuestas 0/1 de la misma persona. Solo cuentan los cambios. Sin corrección.",
            "Two 0/1 responses per person. Only changes contribute. No correction.",
        ),
        Pearson => lang(
            "Relación lineal. La inferencia supone normalidad bivariante.",
            "Linear association. Inference assumes bivariate normality.",
        ),
        Spearman => lang(
            "Relación monótona. Rangos medios y aproximación t.",
            "Monotonic association. Average ranks and t approximation.",
        ),
        MannWhitney => lang(
            "Dos grupos independientes. Rangos con empates, aproximación normal sin corrección de continuidad.",
            "Independent groups. Tie-adjusted ranks, normal approximation without continuity correction.",
        ),
        Wilcoxon => lang(
            "Diferencias X − Y simétricas. Se omiten ceros. Aproximación normal sin corrección de continuidad.",
            "Symmetric X − Y differences. Zeros omitted. Normal approximation without continuity correction.",
        ),
        KruskalWallis => lang(
            "Grupos independientes. Rangos con empates, aproximación χ².",
            "Independent groups. Tie-adjusted ranks, χ² approximation.",
        ),
        Variance | VarianceRatio => lang(
            "Observaciones independientes de poblaciones normales.",
            "Independent observations from normal populations.",
        ),
    }
}
pub fn panel(
    app: &App,
    ui: &mut Ui,
    id: &str,
    old: &Hypothesis,
    estado: &EstadoPaso,
) -> Option<Hypothesis> {
    let mut q = old.clone();
    let tests: &[(&str, &[TestKind])] = &[
        (
            lang("Medias", "Means"),
            &[OneT, PairedT, Welch, Student, Anova],
        ),
        (
            lang("Proporciones y categorías", "Proportions and categories"),
            &[Binomial, Proportions, ChiSquare, Fisher, McNemar],
        ),
        (
            lang("Relaciones y rangos", "Associations and ranks"),
            &[Pearson, Spearman, MannWhitney, Wilcoxon, KruskalWallis],
        ),
        (lang("Varianzas", "Variances"), &[Variance, VarianceRatio]),
    ];
    ui.label(tema::seccion(lang("Contraste", "Test")));
    egui::ComboBox::from_id_salt(("test", id))
        .selected_text(nombre(q.kind))
        .width(ui.available_width())
        .height(430.)
        .show_ui(ui, |ui| {
            for &(group, list) in tests {
                ui.label(tema::seccion(group));
                for &k in list {
                    ui.selectable_value(&mut q.kind, k, nombre(k));
                }
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, nombre(old.kind)));
    let k = q.kind;
    let cols = app.doc.columnas_entrada(id);
    let num = |name: &str| app.doc.etiquetas_en(id, name).is_none();
    if k != old.kind {
        q.null = k.reference().unwrap_or_default();
        q.tail = Tail::Both;
        if !k.categorical() && !num(&q.x) {
            q.x = cols.iter().find(|c| num(c)).cloned().unwrap_or_default()
        }
        if k.single() {
            q.y.clear()
        } else if q.y.is_empty()
            || q.y == q.x
            || (!k.categorical() && !k.grouped() && !num(&q.y))
            || k.grouped() != old.kind.grouped()
        {
            q.y = cols
                .iter()
                .filter(|c| **c != q.x && (k.grouped() || k.categorical() || num(c)))
                .min_by_key(|c| (k.grouped() && num(c), c.eq_ignore_ascii_case("id")))
                .cloned()
                .unwrap_or_default();
        }
    }
    ui.label(tema::meta(help(k)));
    for (axis, v, any) in [
        ("X", &mut q.x, k.categorical()),
        (
            if k.grouped() {
                lang("Grupo", "Group")
            } else {
                "Y"
            },
            &mut q.y,
            k.grouped() || k.categorical(),
        ),
    ]
    .into_iter()
    .take(if k.single() { 1 } else { 2 })
    {
        ui.horizontal(|ui| {
            ui.label(axis);
            egui::ComboBox::from_id_salt((id, axis))
                .selected_text(if v.is_empty() { "—" } else { v.as_str() })
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for name in &cols {
                        if any || num(name) {
                            ui.selectable_value(v, name.clone(), name);
                        }
                    }
                });
        });
    }
    if k.reference().is_some() {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("H₀ · {} =", target(k)));
            ui.add(
                egui::DragValue::new(&mut q.null)
                    .speed(0.01)
                    .max_decimals(8)
                    .custom_parser(crate::formato::parsear_numero),
            );
        });
    }
    if !k.omnibus() {
        ui.horizontal(|ui| {
            ui.label("H₁");
            for (t, s) in [(Tail::Both, "≠"), (Tail::Less, "<"), (Tail::Greater, ">")] {
                ui.selectable_value(&mut q.tail, t, s)
                    .on_hover_text(match t {
                        Tail::Both => lang(
                            "Bilateral · diferencia en cualquier dirección",
                            "Two-sided · either direction",
                        ),
                        Tail::Less => lang("Unilateral · menor", "One-sided · less"),
                        Tail::Greater => lang("Unilateral · mayor", "One-sided · greater"),
                    });
            }
        });
    }
    ui.horizontal(|ui| {
        ui.label("α").on_hover_text(lang(
            "Nivel de significación. Elígelo antes de analizar.",
            "Significance level. Choose it before analysis.",
        ));
        for a in [0.01, 0.05, 0.1] {
            ui.selectable_value(&mut q.alpha, a, format!("{} %", a * 100.));
        }
    });
    if &q != old {
        return Some(q);
    }
    ui.separator();
    ui.label(relation(&q));
    if let EstadoPaso::Vigente(Step::Test { report: r, .. }) = estado {
        let f = &app.formato;
        let reject = r.p <= q.alpha;
        ui.horizontal_wrapped(|ui| {
            ui.heading(p(r.p));
            ui.label(if reject {
                lang("Se rechaza H₀", "Reject H₀")
            } else {
                lang("No se rechaza H₀", "Do not reject H₀")
            });
        });
        if !reject {
            ui.label(tema::meta(lang(
                "Esto no demuestra que H₀ sea cierta.",
                "This does not prove H₀ is true.",
            )));
        }
        if (k == Spearman && r.n < 10)
            || (k == Wilcoxon && r.n < 15)
            || (matches!(k, KruskalWallis | MannWhitney) && r.groups.iter().any(|g| g.1 < 5))
        {
            ui.colored_label(
                tema::ERROR,
                lang(
                    "Muestra pequeña. El valor p es aproximado.",
                    "Small sample. The p-value is approximate.",
                ),
            );
        }
        if r.sparse {
            ui.colored_label(tema::AVISO,lang("Recuentos pequeños. La aproximación puede fallar. En tablas 2 × 2 independientes, usa Fisher.","Small counts. The approximation may be unreliable. Use Fisher for independent 2 × 2 tables."));
        }
        if let Some(table) = &r.contingency {
            ui.label(tema::meta(format!("{} × {}", q.x, q.y)));
            egui::ScrollArea::both()
                .id_salt(("cross", id))
                .max_height(136.)
                .show(ui, |ui| {
                    egui::Grid::new(("cross-grid", id))
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label("X / Y");
                            for name in &table.columns {
                                ui.strong(name);
                            }
                            ui.end_row();
                            for (name, row) in table.rows.iter().zip(&table.counts) {
                                ui.strong(name);
                                for count in row {
                                    ui.label(f.numero(*count));
                                }
                                ui.end_row();
                            }
                        });
                });
        }
        if !r.groups.is_empty() {
            let summary = match k {
                VarianceRatio => target(Variance),
                Proportions => target(Binomial),
                KruskalWallis | MannWhitney => lang("Mediana", "Median"),
                _ => target(OneT),
            };
            egui::ScrollArea::both()
                .id_salt(("groups", id))
                .max_height(140.)
                .show(ui, |ui| {
                    egui::Grid::new(("groups-grid", id))
                        .striped(true)
                        .show(ui, |ui| {
                            ui.strong(lang("Grupo", "Group"));
                            ui.strong("n");
                            ui.strong(summary);
                            ui.end_row();
                            for (name, n, value) in &r.groups {
                                ui.label(name);
                                ui.label(n.to_string());
                                ui.label(f.numero(*value));
                                ui.end_row();
                            }
                        });
                });
            if matches!(
                k,
                Student | Welch | Proportions | VarianceRatio | MannWhitney
            ) {
                ui.label(tema::meta(format!(
                    "{} {} {}",
                    r.groups[0].0,
                    match k {
                        VarianceRatio => "/",
                        MannWhitney => ">",
                        _ => "−",
                    },
                    r.groups[1].0
                )));
            }
        }
        if let Some(e) = r.estimate {
            ui.strong(format!("{} = {}", target(k), f.numero(e)));
            if let Some([l, h]) = r.interval {
                let null = if k.reference().is_some() { q.null } else { 0. };
                let lo = l.min(null);
                let hi = h.max(null);
                if hi > lo && (hi - lo).is_finite() {
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 24.),
                        egui::Sense::hover(),
                    );
                    let at = |v: f64| {
                        egui::pos2(
                            rect.left() + 6. + ((v - lo) / (hi - lo)) as f32 * (rect.width() - 12.),
                            rect.center().y,
                        )
                    };
                    let pen = ui.painter();
                    let dy = egui::vec2(0., 10.);
                    pen.line_segment([at(lo), at(hi)], (1., tema::BORDE));
                    pen.line_segment([at(l), at(h)], (4., tema::ACENTO));
                    pen.line_segment([at(null) - dy, at(null) + dy], (2., tema::TEXTO));
                    pen.circle_filled(at(e), 5., tema::ACENTO);
                }
                ui.label(tema::meta(format!(
                    "{} {:.0} %   [{}, {}]   | H₀",
                    lang("IC bilateral", "Two-sided CI"),
                    100. * (1. - q.alpha),
                    f.numero(l),
                    f.numero(h)
                )));
            }
        }
        if matches!(k, Pearson | Spearman) {
            ui.label(format!("{} = {}", lang("gl", "df"), f.numero(r.df[0])));
        } else {
            ui.label(format!(
                "{} = {}   {}",
                r.symbol,
                f.numero(r.statistic),
                if r.df.is_empty() {
                    String::new()
                } else {
                    format!(
                        "{} = {}",
                        lang("gl", "df"),
                        r.df.iter()
                            .map(|&v| f.numero(v))
                            .collect::<Vec<_>>()
                            .join(" · ")
                    )
                }
            ));
        }
        ui.label(tema::meta(format!(
            "n = {} · {} {}",
            r.n,
            r.missing,
            lang("ausentes", "missing")
        )));
        if r.zeros > 0 {
            ui.label(tema::meta(format!(
                "{} {}",
                r.zeros,
                lang("diferencias nulas excluidas", "zero differences excluded")
            )));
        }
    }
    None
}
