use crate::{app::App, sesion::EstadoPaso, tema, textos::ingles};
use eframe::egui::{self, Ui};
use vs_contract::{
    Hypothesis, Step, Tail,
    TestKind::{self, *},
};

fn lang(es: &'static str, en: &'static str) -> &'static str {
    if ingles() { en } else { es }
}
mod campana;
mod grupos;
pub fn color(k: TestKind) -> egui::Color32 {
    match k {
        OneT | PairedT | Welch | Student | Anova => tema::acento_hover(),
        Binomial | Proportions | ChiSquare | Fisher | McNemar => tema::cat_filtrar(),
        Pearson | Spearman | MannWhitney | Wilcoxon | KruskalWallis => tema::cat_transformar(),
        Variance | VarianceRatio => tema::cat_resumir(),
    }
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
pub fn grupos() -> [(&'static str, &'static [TestKind]); 4] {
    [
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
    ]
}

pub fn configurar(
    doc: &crate::documento::Documento,
    entrada: &str,
    q: &mut Hypothesis,
    previo: TestKind,
) {
    let k = q.kind;
    let cols = doc.columnas_salida(entrada);
    let numericas = doc.numericas(entrada);
    let num = |name: &str| numericas.iter().any(|v| v == name);
    {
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
            || k.grouped() != previo.grouped()
        {
            q.y = cols
                .iter()
                .filter(|c| **c != q.x && (k.grouped() || k.categorical() || num(c)))
                .min_by_key(|c| (k.grouped() && num(c), c.eq_ignore_ascii_case("id")))
                .cloned()
                .unwrap_or_default();
        }
    }
}
pub fn panel(
    app: &mut App,
    ui: &mut Ui,
    id: &str,
    old: &Hypothesis,
    estado: &EstadoPaso,
) -> Option<Hypothesis> {
    let mut q = old.clone();
    ui.label(tema::seccion(lang("Contraste", "Test")));
    egui::ComboBox::from_id_salt(("test", id))
        .selected_text(nombre(q.kind))
        .width(ui.available_width())
        .height(430.)
        .show_ui(ui, |ui| {
            for (group, list) in grupos() {
                ui.label(tema::seccion(group));
                for &k in list {
                    ui.selectable_value(&mut q.kind, k, nombre(k));
                }
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, nombre(old.kind)));
    let k = q.kind;
    if k != old.kind {
        if let Some(input) = app.doc.paso(id).and_then(|p| p.entrada.as_deref()) {
            configurar(&app.doc, input, &mut q, old.kind);
        }
        app.borradores.remove(&format!("{id}:H0"));
        return Some(q);
    }
    let cols = app.doc.columnas_entrada(id);
    let num = |name: &str| app.doc.etiquetas_en(id, name).is_none();
    let (pregunta, ejemplo) = guia(k);
    ui.strong(pregunta);
    ui.collapsing(
        lang("Ejemplo y supuestos", "Example and assumptions"),
        |ui| {
            ui.label(ejemplo);
            ui.label(tema::meta(help(k)));
        },
    );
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
    let mut invalid = false;
    if k.reference().is_some() {
        let key = format!("{id}:H0");
        let mut text = app
            .borradores
            .remove(&key)
            .unwrap_or_else(|| app.formato.editable(q.null));
        ui.label(format!("H₀ · {}", target(k)));
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut text)
                    .id_salt(("null", id))
                    .desired_width((ui.available_width() - 88.).max(60.))
                    .font(egui::TextStyle::Monospace),
            );
            field.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::TextInput,
                    true,
                    lang("Valor de H₀", "Null value"),
                )
            });
            let value = crate::formato::parsear_numero(&text).filter(|&v| match k {
                Binomial => v > 0. && v < 1.,
                Variance | VarianceRatio => v > 0.,
                _ => true,
            });
            let apply = ui
                .add_enabled(value.is_some(), egui::Button::new(lang("Aplicar", "Apply")))
                .clicked();
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return;
            }
            if let Some(v) = value
                && (field.lost_focus() || apply)
            {
                q.null = v;
                return;
            }
            invalid = value.is_none();
            if field.has_focus() || invalid {
                app.borradores.insert(key, text);
            }
        });
        if invalid {
            ui.colored_label(
                tema::error(),
                match k {
                    Binomial => lang(
                        "Introduce una probabilidad entre 0 y 1.",
                        "Enter a probability between 0 and 1.",
                    ),
                    Variance | VarianceRatio => {
                        lang("Introduce un valor positivo.", "Enter a positive value.")
                    }
                    _ => lang(
                        "Escribe un número o pulsa Esc para cancelar.",
                        "Enter a number or press Esc to cancel.",
                    ),
                },
            );
        }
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
    if invalid {
        return None;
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
                tema::error(),
                lang(
                    "Muestra pequeña. El valor p es aproximado.",
                    "Small sample. The p-value is approximate.",
                ),
            );
        }
        if r.sparse {
            ui.colored_label(tema::aviso(),lang("Recuentos pequeños. La aproximación puede fallar. En tablas 2 × 2 independientes, usa Fisher.","Small counts. The approximation may be unreliable. Use Fisher for independent 2 × 2 tables."));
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
                    pen.line_segment([at(lo), at(hi)], (1., tema::borde()));
                    pen.line_segment([at(l), at(h)], (4., tema::acento()));
                    pen.line_segment([at(null) - dy, at(null) + dy], (2., tema::texto()));
                    pen.circle_filled(at(e), 5., tema::acento());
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

pub fn guia(k: TestKind) -> (&'static str, &'static str) {
    let (es, en, ej, ex) = match k {
        OneT => (
            "¿Difiere la media de un valor?",
            "Does the mean differ from a value?",
            "Compara el peso medio de los paquetes con los 500 g de la etiqueta.",
            "Compare the average pack weight with the 500 g on the label.",
        ),
        PairedT => (
            "¿Cómo cambia la media en las mismas personas?",
            "Does the mean change in the same people?",
            "Conecta nota final a X e inicial a Y. Una diferencia positiva indica mejora media.",
            "Use final scores for X and initial scores for Y. A positive mean difference indicates improvement.",
        ),
        Welch => (
            "Compara dos medias sin exigir igual dispersión.",
            "Compare means with unequal spreads.",
            "X es la nota y Grupo el turno de mañana o tarde. Cada estudiante pertenece a un turno.",
            "X is the score and Group is the morning or afternoon class. Each student attends one class.",
        ),
        Student => (
            "Compara medias con varianzas similares.",
            "Compare means with similar variances.",
            "Compara dos líneas de producción si su variabilidad es similar. Si dudas, usa Welch.",
            "Compare two production lines with similar variability. If unsure, use Welch.",
        ),
        Anova => (
            "¿Difiere alguna media entre varios grupos?",
            "Do any group means differ?",
            "Compara las notas de tres métodos docentes. El contraste global no identifica qué pares difieren.",
            "Compare grades across three teaching methods. The global test does not identify which pairs differ.",
        ),
        Binomial => (
            "¿Coincide la tasa de éxito con una referencia?",
            "Does the success rate match a target?",
            "Codifica cada lanzamiento como 1 o 0 y contrasta una probabilidad de 0,5.",
            "Code each coin toss as 1 or 0 and test a probability of 0.5.",
        ),
        Proportions => (
            "¿Difieren dos tasas independientes?",
            "Do independent rates differ?",
            "Compara aprobados (1) y suspensos (0) entre dos grupos de alumnos.",
            "Compare pass (1) and fail (0) rates between two classes.",
        ),
        ChiSquare => (
            "¿Están asociadas dos categorías?",
            "Are two categories associated?",
            "Cruza facultad con medio de transporte y compara los recuentos con los esperados bajo independencia.",
            "Cross faculty with travel mode and compare counts with those expected under independence.",
        ),
        Fisher => (
            "Asociación exacta en una tabla 2 × 2.",
            "Exact association in a 2 × 2 table.",
            "Compara éxito o fracaso en dos grupos pequeños. Cada fila representa un participante.",
            "Compare success or failure in two small groups. Each row represents one participant.",
        ),
        McNemar => (
            "¿Cambian las respuestas sí/no por persona?",
            "Do paired yes/no responses change?",
            "Compara una respuesta antes y después de un curso. Importan los cambios 0 a 1 y 1 a 0.",
            "Compare responses before and after a course. Only switches from 0 to 1 or 1 to 0 count.",
        ),
        Pearson => (
            "¿Hay una relación lineal?",
            "Is there a linear association?",
            "Relaciona horas de estudio y nota. Una curva puede tener correlación lineal cero.",
            "Relate study hours to grades. A curve can have zero linear correlation.",
        ),
        Spearman => (
            "¿Suben o bajan juntas las posiciones?",
            "Do ranks move together?",
            "Relaciona el orden de llegada con el puesto en el entrenamiento, sin exigir una recta.",
            "Compare race positions with training ranks without assuming a straight line.",
        ),
        MannWhitney => (
            "Compara rangos de dos grupos independientes.",
            "Compare ranks in two independent groups.",
            "Compara esperas en dos oficinas. El efecto mide con qué frecuencia A supera a B, contando medio empate.",
            "Compare waiting times at two offices. The effect counts how often A exceeds B, giving ties half weight.",
        ),
        Wilcoxon => (
            "Compara diferencias pareadas por rangos.",
            "Compare paired differences by rank.",
            "Para cada corredor resta dos tiempos. Compara los rangos de los cambios positivos y negativos.",
            "Subtract two times per runner. Compare ranks of positive and negative changes.",
        ),
        KruskalWallis => (
            "Compara distribuciones entre varios grupos.",
            "Compare distributions across groups.",
            "Compara la satisfacción de 1 a 5 en tres sedes independientes mediante sus rangos.",
            "Compare satisfaction ranks on a 1–5 scale across three sites.",
        ),
        Variance => (
            "¿Difiere la variabilidad de la prevista?",
            "Does variability differ from a target?",
            "Si la desviación prevista es 3 mm, introduce 9 mm² como varianza de referencia.",
            "If the expected standard deviation is 3 mm, enter 9 mm² as the reference variance.",
        ),
        VarianceRatio => (
            "¿Es un grupo más variable que el otro?",
            "Is one group more variable?",
            "Compara la precisión de dos máquinas. Una razón de varianzas de 1 representa igual dispersión.",
            "Compare two machines. A variance ratio of 1 represents equal spread.",
        ),
    };
    (lang(es, en), lang(ej, ex))
}

fn conclusion(k: TestKind, significant: bool) -> &'static str {
    if !significant {
        return lang(
            "Los datos no bastan para rechazar H₀. Esto no demuestra igualdad.",
            "Insufficient evidence to reject H₀. This does not establish equality.",
        );
    }
    match k {
        OneT => lang(
            "La media difiere de la referencia.",
            "The mean differs from the reference.",
        ),
        PairedT => lang(
            "El cambio medio difiere del valor propuesto.",
            "The mean change differs from the proposed value.",
        ),
        Student | Welch => lang(
            "La diferencia de medias se aparta de la propuesta.",
            "The mean difference departs from the proposed value.",
        ),
        Anova => lang(
            "Al menos una media difiere. El ANOVA no identifica qué pares.",
            "At least one mean differs. ANOVA does not identify which pairs.",
        ),
        Binomial => lang(
            "La tasa de éxito difiere de la prevista.",
            "The success rate differs from the prediction.",
        ),
        Proportions => lang(
            "Las tasas de éxito difieren entre grupos.",
            "Success rates differ between groups.",
        ),
        ChiSquare | Fisher => lang(
            "Hay evidencia de asociación entre las categorías.",
            "Evidence of association between the categories.",
        ),
        McNemar => lang(
            "Los cambios en una dirección predominan sobre los de la otra.",
            "Changes in one direction outweigh the reverse.",
        ),
        Pearson => lang(
            "Hay evidencia de una relación lineal.",
            "Evidence of a linear association.",
        ),
        Spearman => lang(
            "Hay evidencia de asociación entre los rangos.",
            "Evidence of association between ranks.",
        ),
        MannWhitney | KruskalWallis => lang(
            "Los rangos difieren entre grupos. Las medianas por sí solas no explican el contraste.",
            "Ranks differ across groups. Medians alone do not explain this test.",
        ),
        Wilcoxon => lang(
            "Los rangos con signo indican un desplazamiento respecto a la referencia.",
            "Signed ranks suggest a shift from the reference.",
        ),
        Variance => lang(
            "La varianza difiere de la propuesta.",
            "The variance differs from the proposed value.",
        ),
        VarianceRatio => lang(
            "La razón de varianzas difiere de la propuesta.",
            "The variance ratio differs from the proposed value.",
        ),
    }
}

pub fn grafico(ui: &mut Ui, id: &str, q: &Hypothesis, r: &vs_contract::TestReport) {
    let f = crate::formato::Formato {
        decimales: 3,
        ..Default::default()
    };
    let k = q.kind;
    egui::ScrollArea::both()
        .id_salt("test-result")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let width = ui.available_width().max(260.);
            ui.set_width(width);
            let small = r.sparse
                || (k == Spearman && r.n < 10)
                || (k == Wilcoxon && r.n < 15)
                || (matches!(k, KruskalWallis | MannWhitney) && r.groups.iter().any(|g| g.1 < 5));
            let text = if small {
                lang(
                    "Muestra pequeña. Interpreta el valor p aproximado con cautela.",
                    "Small sample. Interpret the approximate p-value cautiously.",
                )
            } else {
                conclusion(k, r.p <= q.alpha)
            };
            ui.label(
                egui::RichText::new(format!("{}   ·   {text}", p(r.p))).color(if small {
                    tema::aviso()
                } else {
                    tema::texto()
                }),
            );
            let height = (ui.available_height() - 42.).clamp(108., 190.);
            let curve = campana::Curve::new(q, r);
            let effect = matches!(k, Student | Welch | OneT | PairedT)
                .then(|| r.estimate.zip(r.interval))
                .flatten();
            let Some(curve) = curve else {
                datos(ui, q, r, height, f);
                return;
            };
            let cols = if width >= 1020. && effect.is_some() {
                3
            } else if width >= 560. {
                2
            } else {
                1
            };
            let key = ui.scope_id().with(("test-view", id, q.kind as u8));
            let mut view = ui.data(|d| d.get_temp::<u8>(key)).unwrap_or(0);
            ui.spacing_mut().item_spacing.x = 24.;
            ui.columns(cols, |cells| {
                for (i, cell) in cells.iter_mut().enumerate() {
                    cell.spacing_mut().item_spacing.x = 8.;
                    if i > 0 {
                        let top = cell.cursor().min;
                        cell.painter().vline(
                            top.x - 12.,
                            top.y..=top.y + height + 18.,
                            (1., tema::separador()),
                        );
                    }
                }
                if cols > 1 {
                    datos(&mut cells[0], q, r, height, f);
                }
                if cols == 3
                    && let Some(e) = effect
                {
                    grupos::effect(&mut cells[1], q, r, e, height, f);
                }
                let panel = &mut cells[cols - 1];
                let switch = cols == 1 || (cols == 2 && effect.is_some());
                if switch {
                    panel.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut view, 0, lang("Valor p", "P-value"));
                        if effect.is_some() {
                            ui.selectable_value(&mut view, 1, lang("Efecto", "Effect"));
                        }
                        if cols == 1 {
                            ui.selectable_value(
                                &mut view,
                                2,
                                lang("Observaciones", "Observations"),
                            );
                        }
                    });
                    panel.data_mut(|d| d.insert_temp(key, view));
                    if view == 1
                        && let Some(e) = effect
                    {
                        grupos::effect(panel, q, r, e, (height - 28.).max(106.), f);
                        return;
                    }
                    if view == 2 && cols == 1 {
                        datos(panel, q, r, height - 28., f);
                        return;
                    }
                }
                curve.draw(
                    panel,
                    q,
                    if switch {
                        (height - 44.).max(90.)
                    } else {
                        height
                    },
                    f,
                );
            });
        });
}
fn datos(
    ui: &mut Ui,
    q: &Hypothesis,
    r: &vs_contract::TestReport,
    height: f32,
    f: crate::formato::Formato,
) {
    use egui::{Align2, FontId, Rect, Sense, pos2, vec2};
    use vs_contract::TestPlot;
    let k = q.kind;
    let width = ui.available_width();
    let blue = tema::acento();
    let teal = egui::Color32::from_rgb(0, 122, 125);
    match &r.plot {
        Some(TestPlot::Groups {
            range,
            distributions,
        }) => grupos::draw(ui, q, r, *range, distributions, height, f),
        Some(TestPlot::Histogram { lo, hi, bins }) => {
            let name = if k == PairedT {
                format!("{} − {}", q.x, q.y)
            } else {
                q.x.clone()
            };
            ui.label(tema::meta(format!(
                "{} · {name} · n = {}",
                lang("Frecuencias", "Frequencies"),
                r.n
            )));
            let (area, res) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let rect = area.shrink2(vec2(5., 12.));
            let pen = ui.painter();
            let max = *bins.iter().max().unwrap_or(&1) as f32;
            let step = rect.width() / bins.len() as f32;
            for (i, &n) in bins.iter().enumerate() {
                let left = rect.left() + step * i as f32;
                let bar = Rect::from_min_max(
                    pos2(left, rect.bottom() - rect.height() * n as f32 / max),
                    pos2(left + step * 0.94, rect.bottom()),
                );
                if n > 0 {
                    pen.rect_filled(bar, 3., teal);
                }
                if step > 35. && n > 0 {
                    pen.text(
                        bar.center_top(),
                        Align2::CENTER_BOTTOM,
                        n.to_string(),
                        FontId::proportional(11.),
                        tema::texto(),
                    );
                }
                if res.hover_pos().is_some_and(|p| bar.contains(p)) {
                    let edge = |j: usize| f.numero(lo + (hi - lo) * j as f64 / bins.len() as f64);
                    res.clone()
                        .on_hover_text(format!("{} – {} · n = {n}", edge(i), edge(i + 1)));
                }
            }
            if k != Variance && *hi > *lo && (*lo..=*hi).contains(&q.null) {
                let x = rect.left() + rect.width() * ((q.null - lo) / (hi - lo)) as f32;
                pen.line_segment(
                    [pos2(x, rect.top()), pos2(x, rect.bottom())],
                    (2., tema::texto()),
                );
                pen.text(
                    pos2(x.clamp(rect.left() + 12., rect.right() - 12.), rect.top()),
                    Align2::CENTER_BOTTOM,
                    "H₀",
                    FontId::proportional(11.),
                    tema::texto(),
                );
            }
            for (xy, align, num) in [
                (rect.left_bottom(), Align2::LEFT_TOP, *lo),
                (rect.right_bottom(), Align2::RIGHT_TOP, *hi),
            ] {
                pen.text(
                    xy,
                    align,
                    f.numero(num),
                    FontId::proportional(11.),
                    tema::tenue(),
                );
            }
        }
        Some(TestPlot::Scatter { x, y, points }) => {
            ui.label(tema::meta(format!(
                "{} · X {} · Y {} · {} / {}",
                if k == Pearson {
                    lang("Valores", "Values")
                } else {
                    lang("Rangos", "Ranks")
                },
                q.x,
                q.y,
                points.len(),
                r.n
            )));
            let (area, res) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let rect = Rect::from_min_max(area.min + vec2(58., 8.), area.max - vec2(12., 17.));
            let pen = ui.painter();
            for i in 0..=4 {
                let t = i as f32 / 4.;
                let y = rect.top() + rect.height() * t;
                pen.line_segment(
                    [pos2(rect.left(), y), pos2(rect.right(), y)],
                    (1., tema::borde()),
                );
            }
            for (v, at, align) in [
                (x[0], rect.left_bottom(), Align2::LEFT_TOP),
                (x[1], rect.right_bottom(), Align2::RIGHT_TOP),
                (
                    y[0],
                    rect.left_bottom() - vec2(6., 0.),
                    Align2::RIGHT_CENTER,
                ),
                (y[1], rect.left_top() - vec2(6., 0.), Align2::RIGHT_CENTER),
            ] {
                pen.text(
                    at,
                    align,
                    f.compacto(v),
                    FontId::proportional(12.),
                    tema::tenue(),
                );
            }
            let mut tip = None;
            for &[a, b] in points {
                let pt = pos2(
                    rect.left() + rect.width() * ((a - x[0]) / (x[1] - x[0])) as f32,
                    rect.bottom() - rect.height() * ((b - y[0]) / (y[1] - y[0])) as f32,
                );
                pen.circle_filled(pt, 3.3, blue.gamma_multiply(0.75));
                if res.hover_pos().is_some_and(|p| p.distance(pt) < 5.) {
                    tip = Some(format!("X = {} · Y = {}", f.numero(a), f.numero(b)));
                }
            }
            if let Some(tip) = tip {
                res.on_hover_text(tip);
            }
        }
        _ => {
            let mut bars: Vec<(String, f64)> = Vec::new();
            let title = if let Some(cross) = &r.contingency {
                for (row, cells) in cross.rows.iter().zip(&cross.counts) {
                    for (col, &count) in cross.columns.iter().zip(cells) {
                        bars.push((format!("{row} · {col}"), count));
                    }
                }
                lang(
                    "Frecuencias observadas · X × Y",
                    "Observed frequencies · X × Y",
                )
            } else if let Some(TestPlot::Changes { up, down }) = &r.plot {
                bars.extend([
                    (lang("De 0 a 1", "0 to 1").into(), *up as f64),
                    (lang("De 1 a 0", "1 to 0").into(), *down as f64),
                ]);
                lang("Cambios entre X e Y", "Changes from X to Y")
            } else if k == Wilcoxon {
                let n = r.n as f64;
                bars.extend([
                    ("+".into(), r.statistic),
                    ("−".into(), n * (n + 1.) / 2. - r.statistic),
                ]);
                lang("Suma de rangos por signo", "Rank sums by sign")
            } else if k == Binomial {
                bars.extend([
                    (
                        lang("Observada", "Observed").into(),
                        r.estimate.unwrap_or_default() * 100.,
                    ),
                    ("H₀".into(), q.null * 100.),
                ]);
                lang("Éxitos (%)", "Success (%)")
            } else {
                bars.extend(r.groups.iter().map(|(name, _, v)| {
                    (name.clone(), if k == Proportions { 100. * v } else { *v })
                }));
                match k {
                    VarianceRatio => lang("Varianza por grupo", "Variance by group"),
                    Proportions => lang("Éxitos (%)", "Success (%)"),
                    MannWhitney | KruskalWallis => lang("Mediana por grupo", "Median by group"),
                    _ => lang("Media por grupo", "Group means"),
                }
            };
            ui.label(tema::seccion(title));
            let low = bars.iter().map(|v| v.1).fold(0., f64::min);
            let high = if matches!(k, Binomial | Proportions) {
                100.
            } else {
                bars.iter().map(|v| v.1).fold(0., f64::max)
            };
            for (i, (name, v)) in bars.iter().enumerate() {
                let (area, res) = ui.allocate_exact_size(vec2(width, 24.), Sense::hover());
                if !ui.is_rect_visible(area) {
                    continue;
                }
                let pen = ui.painter();
                let rect = Rect::from_min_max(
                    area.min + vec2((width * 0.28).min(170.), 5.),
                    area.max - vec2(78., 5.),
                );
                let at = |value: f64| {
                    rect.left()
                        + rect.width()
                            * ((value - low) / (high - low).max(f64::MIN_POSITIVE)) as f32
                };
                pen.rect_filled(rect, 3., tema::panel_hundido());
                pen.rect_filled(
                    Rect::from_two_pos(pos2(at(0.), rect.top()), pos2(at(*v), rect.bottom())),
                    3.,
                    if i % 2 == 0 { blue } else { teal },
                );
                pen.with_clip_rect(Rect::from_min_max(
                    area.min,
                    pos2(rect.left() - 6., area.bottom()),
                ))
                .text(
                    area.left_center(),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(13.),
                    tema::texto(),
                );
                pen.text(
                    area.right_center(),
                    Align2::RIGHT_CENTER,
                    f.compacto(*v),
                    FontId::proportional(13.),
                    tema::texto(),
                );
                res.on_hover_text(format!("{name} · {}", f.numero(*v)));
            }
        }
    }
}
