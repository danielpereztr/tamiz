use crate::{app::App, catalogo, documento::Operacion, formato::Formato};
use eframe::egui;
use vs_contract::{Page, Step, SummaryOutput};

#[derive(Clone)]
enum Cell {
    Text(String),
    Number(f64),
    Empty,
}

#[derive(Clone)]
pub struct Tabla {
    title: String,
    detail: String,
    headers: Vec<String>,
    rows: Vec<Vec<Cell>>,
}

impl Tabla {
    pub(crate) fn compact(&self) -> String {
        let mut lines = vec![format!("{} · {}", self.title, self.detail)];
        for row in &self.rows {
            if let [Cell::Text(name), Cell::Number(v)] = row.as_slice() {
                if name.starts_with("n · ") {
                    continue;
                }
                lines.push(
                    format!("{name} = {v:.6}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_owned(),
                );
                if *v != 0. && v.abs() < 0.0001 {
                    *lines.last_mut().unwrap() = format!("{name} = {v:.4e}");
                }
            }
        }
        lines.join("\n").chars().take(2200).collect()
    }

    pub fn pagina(page: &Page, name: &str, index: u64) -> Self {
        Self {
            title: name.into(),
            detail: (if crate::textos::ingles() {
                format!(
                    "Page {} · {} of {} rows",
                    index + 1,
                    page.rows.len(),
                    page.total
                )
            } else {
                format!(
                    "Página {} · {} de {} filas",
                    index + 1,
                    page.rows.len(),
                    page.total
                )
            }),
            headers: page.columns.clone(),
            rows: page
                .rows
                .iter()
                .map(|row| {
                    row.cells
                        .iter()
                        .enumerate()
                        .map(|(i, v)| {
                            page.label(row, i).map_or_else(
                                || v.map_or(Cell::Empty, Cell::Number),
                                |s| Cell::Text(s.to_owned()),
                            )
                        })
                        .collect()
                })
                .collect(),
        }
    }

    pub fn coeficientes(y: &str, r: &vs_contract::ModelReport) -> Self {
        let mut rows = Vec::new();
        if let Some(fit) = &r.fit {
            let terms = std::iter::once((
                crate::textos::tr("Constante"),
                r.intercept.unwrap_or_default(),
            ))
            .chain(r.coefficients.iter().map(|(n, b)| (n.as_str(), *b)));
            for ((name, b), term) in terms.zip(&fit.terms) {
                rows.push(vec![
                    Cell::Text(name.into()),
                    Cell::Number(b),
                    Cell::Number(term.se),
                    term.test.map_or(Cell::Empty, |(t, _)| Cell::Number(t)),
                    term.test.map_or(Cell::Empty, |(_, p)| Cell::Number(p)),
                    Cell::Number(term.interval[0]),
                    Cell::Number(term.interval[1]),
                    Cell::Text(term.test.map_or("", |(_, p)| stars(p)).into()),
                ]);
            }
        }
        Self {
            title: crate::textos::tr("Regresión lineal").into(),
            detail: (if crate::textos::ingles() {
                format!("Y · {y} · {} training observations", r.training)
            } else {
                format!("Y · {y} · {} observaciones de entrenamiento", r.training)
            }),
            headers: [
                crate::textos::tr("Término"),
                crate::textos::tr("Coeficiente"),
                crate::textos::tr("Error típico"),
                "t",
                crate::textos::tr("Valor p"),
                crate::textos::tr("IC 95 % inferior"),
                crate::textos::tr("IC 95 % superior"),
                "Sig.",
            ]
            .map(String::from)
            .to_vec(),
            rows,
        }
    }

    pub fn resultado(step: &Step, op: &Operacion, f: &Formato) -> Self {
        let mut table = Self {
            title: catalogo::titulo_paso(op, f),
            detail: catalogo::expresion(op, f),
            headers: vec![
                crate::textos::tr("Indicador").into(),
                crate::textos::tr("Valor").into(),
            ],
            rows: vec![],
        };
        let mut add = |name: &str, value: f64| {
            table
                .rows
                .push(vec![Cell::Text(name.into()), Cell::Number(value)])
        };
        match step {
            Step::Shaped { rows, width, .. } => {
                add(crate::textos::tr("Filas"), *rows as f64);
                add("Variables", *width as f64);
            }
            Step::Survival { survival: r, .. } => {
                add("n", r.n as f64);
                add(crate::textos::tr("Ausentes"), r.missing as f64);
                for (k, v) in r.metrics() {
                    add(&k, v)
                }
            }
            Step::Test { report: r, .. } => {
                add("n", r.n as f64);
                add(crate::textos::tr("Ausentes"), r.missing as f64);
                if let Operacion::Contraste(q) = op {
                    add("α", q.alpha);
                    for (key, v) in r.metrics() {
                        add(
                            match key {
                                "statistic" => &r.symbol,
                                "estimate" => crate::contrastes::target(q.kind),
                                "lower" => {
                                    if crate::textos::ingles() {
                                        "Lower CI"
                                    } else {
                                        "IC inferior"
                                    }
                                }
                                "upper" => {
                                    if crate::textos::ingles() {
                                        "Upper CI"
                                    } else {
                                        "IC superior"
                                    }
                                }
                                _ => key,
                            },
                            v,
                        )
                    }
                    for (name, n, _) in &r.groups {
                        add(&format!("n · {name}"), *n as f64);
                    }
                    if r.zeros > 0 {
                        add(
                            if crate::textos::ingles() {
                                "Zero differences"
                            } else {
                                "Diferencias nulas"
                            },
                            r.zeros as f64,
                        );
                    }
                }
            }
            Step::Pair {
                value, n, missing, ..
            } => {
                add(&table.title, *value);
                add(crate::textos::tr("Pares completos"), *n as f64);
                add(crate::textos::tr("Pares omitidos"), *missing as f64);
            }
            Step::Source { rows, .. } => add(crate::textos::tr("Filas"), *rows as f64),
            Step::Derive {
                rows,
                missing_output,
                ..
            } => {
                add(crate::textos::tr("Filas"), *rows as f64);
                add(crate::textos::tr("Sin resultado"), *missing_output as f64);
            }
            Step::Filter {
                rows,
                excluded_false,
                excluded_missing,
                ..
            } => {
                add(crate::textos::tr("Incluidas"), *rows as f64);
                add(
                    crate::textos::tr("Excluidas por condición"),
                    *excluded_false as f64,
                );
                add(
                    crate::textos::tr("Excluidas por ausencia"),
                    *excluded_missing as f64,
                );
            }
            Step::Mean {
                value,
                sum,
                n,
                missing,
                ..
            } => {
                add(crate::textos::tr("Media"), *value);
                add(crate::textos::tr("Suma"), *sum);
                add(crate::textos::tr("Valores válidos"), *n as f64);
                add(crate::textos::tr("Ausentes"), *missing as f64);
            }
            Step::Summary {
                output, n, missing, ..
            } => {
                match output {
                    SummaryOutput::Count { value } => add(&table.title, *value as f64),
                    SummaryOutput::Scalar { value } => add(&table.title, *value),
                    SummaryOutput::Quartiles { q1, median, q3 } => {
                        add(crate::textos::tr("Primer cuartil"), *q1);
                        add(crate::textos::tr("Mediana"), *median);
                        add(crate::textos::tr("Tercer cuartil"), *q3);
                    }
                }
                add(crate::textos::tr("Valores válidos"), *n as f64);
                add(crate::textos::tr("Ausentes"), *missing as f64);
            }
            Step::Model { report: r, .. } => {
                add(crate::textos::tr("Entrenamiento"), r.training as f64);
                add(crate::textos::tr("Validación"), r.validation as f64);
                add(crate::textos::tr("Excluidos"), r.excluded as f64);
                if let Some(m) = &r.multiclass {
                    add(crate::textos::tr("Acierto (%)"), m.accuracy * 100.);
                    add(crate::textos::tr("Pérdida logarítmica"), m.log_loss);
                } else {
                    add(crate::textos::tr("RMSE de validación"), r.rmse);
                    add(crate::textos::tr("RMSE de referencia"), r.baseline_rmse);
                    add(crate::textos::tr("Error absoluto medio"), r.mae);
                }
                if let Some(v) = r.r_squared {
                    add(crate::textos::tr("R² de validación"), v);
                }
                if let Some(fit) = &r.fit {
                    if let Some(v) = fit.r2 {
                        add(crate::textos::tr("R² de ajuste"), v);
                    }
                    if let Some(v) = fit.adjusted {
                        add(crate::textos::tr("R² ajustado"), v);
                    }
                    add(
                        crate::textos::tr("Grados de libertad residuales"),
                        fit.df as f64,
                    );
                    add(crate::textos::tr("Error residual"), fit.residual_error);
                    if let Some((stat, p)) = fit.f_test {
                        add("F", stat);
                        add(crate::textos::tr("p de F"), p);
                    }
                    for (name, t) in std::iter::once(crate::textos::tr("Constante"))
                        .chain(r.coefficients.iter().map(|c| c.0.as_str()))
                        .zip(&fit.terms)
                    {
                        add(
                            &(if crate::textos::ingles() {
                                format!("{name} · Standard error")
                            } else {
                                format!("{name} · Error típico")
                            }),
                            t.se,
                        );
                        if let Some((stat, p)) = t.test {
                            add(&format!("{name} · t"), stat);
                            add(&format!("{name} · p"), p);
                        }
                        add(
                            &(if crate::textos::ingles() {
                                format!("{name} · 95% CI lower")
                            } else {
                                format!("{name} · IC 95 % inferior")
                            }),
                            t.interval[0],
                        );
                        add(
                            &(if crate::textos::ingles() {
                                format!("{name} · 95% CI upper")
                            } else {
                                format!("{name} · IC 95 % superior")
                            }),
                            t.interval[1],
                        );
                    }
                }
                if let Some(v) = r.intercept {
                    add(crate::textos::tr("Constante"), v);
                }
                for (name, v) in &r.coefficients {
                    add(
                        &(if crate::textos::ingles() {
                            format!("Coefficient of {name}")
                        } else {
                            format!("Coeficiente de {name}")
                        }),
                        *v,
                    );
                }
                if let Some([[tn, fp], [fn_, tp]]) = r.confusion {
                    add(crate::textos::tr("Negativos correctos"), tn as f64);
                    add(crate::textos::tr("Falsos positivos"), fp as f64);
                    add(crate::textos::tr("Falsos negativos"), fn_ as f64);
                    add(crate::textos::tr("Positivos correctos"), tp as f64);
                    for (nombre, valor) in crate::formato::clasificacion([[tn, fp], [fn_, tp]]) {
                        if let Some(v) = valor {
                            add(&format!("{nombre} (%)"), v);
                        }
                    }
                }
                if let Operacion::Calcular { operador, .. } = op {
                    use vs_contract::Arithmetic::*;
                    match operador {
                        Logistic { threshold } => {
                            add(crate::textos::tr("Umbral (%)"), *threshold as f64)
                        }
                        Neural { hidden, epochs } | Deep { hidden, epochs, .. } => {
                            add(crate::textos::tr("Neuronas · capa 1"), *hidden as f64);
                            if let Deep { second, .. } = operador {
                                add(crate::textos::tr("Neuronas · capa 2"), *second as f64);
                            }
                            add(crate::textos::tr("Épocas"), *epochs as f64);
                        }
                        _ => {}
                    }
                }
            }
        }
        table
    }

    pub(crate) fn render(&self, excel: bool, f: &Formato) -> (String, String) {
        let coef =
            !excel && self.headers.len() == 8 && self.headers[0] == crate::textos::tr("Término");
        let mut compacta;
        if coef {
            compacta = self.clone();
            compacta.detail.push_str(&format!(" · {}", legend()));
            compacta.headers.truncate(5);
            compacta.headers[1] = "Coef.".into();
            compacta.headers[2] = crate::textos::tr("EE").into();
            compacta.headers[4] = "p".into();
            compacta.headers.push(crate::textos::tr("IC 95 %").into());
            let fmt = Formato { decimales: 3, ..*f };
            for row in &mut compacta.rows {
                let [Cell::Number(a), Cell::Number(b)] = &row[5..7] else {
                    continue;
                };
                let intervalo = format!("[{}; {}]", fmt.compacto(*a), fmt.compacto(*b));
                if let Cell::Text(sig) = row[7].clone()
                    && !sig.is_empty()
                    && let Cell::Number(v) = row[1]
                {
                    row[1] = Cell::Text(format!("{} {sig}", fmt.compacto(v)));
                }
                row.truncate(5);
                if matches!(row[4],Cell::Number(v) if v<0.001) {
                    row[4] = Cell::Text(if f.coma { "< 0,001" } else { "< 0.001" }.into());
                }
                row.push(Cell::Text(intervalo));
            }
            return compacta.render(false, &fmt);
        }
        let mut html = String::from(
            "<div xmlns:x='urn:schemas-microsoft-com:office:excel' style='font-family:Calibri,Arial,sans-serif;color:#193352'>",
        );
        let mut text = String::new();
        if !excel {
            html.push_str(&format!("<p style='font-size:12pt;font-weight:bold;color:#17365D;margin-bottom:4pt'>{}</p><p style='font-size:10pt;color:#435974;margin-top:0'>{}</p>",escape(&self.title),escape(&self.detail)));
            text.push_str(&format!("{}\n{}\n", self.title, self.detail));
        }
        if !excel {
            html.push_str("<table width='100%' cellspacing='0' cellpadding='2' style='width:100%;border-collapse:collapse;font-family:Calibri,Arial,sans-serif;font-size:9pt'>");
        } else {
            html.push_str("<table border='1' cellspacing='0' cellpadding='5' style='border-collapse:collapse;font-family:Calibri,Arial,sans-serif;font-size:11pt'>");
        }
        let mut headers = self.headers.clone();
        if excel
            && headers == [crate::textos::tr("Indicador"), crate::textos::tr("Valor")]
            && self
                .rows
                .first()
                .is_some_and(|r| matches!(r.first(), Some(Cell::Text(_))))
        {
            headers[0] = format!("{} · {}", self.title, self.detail);
        }
        let header = headers.into_iter().map(Cell::Text).collect::<Vec<_>>();
        for (index, row) in std::iter::once(&header).chain(self.rows.iter()).enumerate() {
            if index > 0 {
                text.push_str("\r\n");
            }
            html.push_str(if index == 0 { "<thead><tr>" } else { "<tr>" });
            let (bg, fg, weight) = match index {
                0 => ("#17365D", "#FFFFFF", "bold"),
                n if n % 2 == 0 => ("#EDF3FB", "#193352", "normal"),
                _ => ("#FFFFFF", "#193352", "normal"),
            };
            for (j, cell) in row.iter().enumerate() {
                if j > 0 {
                    text.push('\t');
                }
                let (content, align, attr) = match cell {
                    Cell::Number(n) => {
                        let value = if excel { f.editable(*n) } else { f.numero(*n) };
                        (
                            value,
                            "right",
                            if excel {
                                format!(" x:num=\"{n}\" sdval=\"{n}\" sdnum=\"1033;0;General\"")
                            } else {
                                String::new()
                            },
                        )
                    }
                    Cell::Text(s) => {
                        let mut clean = s.replace(['\n', '\r', '\t'], " ");
                        if excel && clean.trim_start().starts_with(['=', '+', '-', '@']) {
                            clean.insert(0, '\'');
                        }
                        (clean, "left", String::new())
                    }
                    Cell::Empty => (String::new(), "left", String::new()),
                };
                text.push_str(&content);
                html.push_str(&format!("<td{attr} bgcolor='{bg}' align='{align}' style='border:1px solid #CBD8E8;background-color:{bg};color:{fg};font-weight:{weight};padding:2pt 3pt;text-align:{align}'>{}</td>",escape(&content)));
            }
            html.push_str(if index == 0 { "</tr></thead>" } else { "</tr>" });
        }
        html.push_str("</table>");
        if !excel && self.rows.iter().flatten().any(|c| matches!(c, Cell::Empty)) {
            html.push_str(if crate::textos::ingles(){"<p style='font-size:9pt;color:#526682'>Tamiz · Empty cells indicate missing values.</p>"}else{"<p style='font-size:9pt;color:#526682'>Tamiz · Las celdas vacías indican datos ausentes.</p>"});
        }
        html.push_str("</div>");
        (html, text)
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn stars(p: f64) -> &'static str {
    if p < 0.001 {
        "***"
    } else if p < 0.01 {
        "**"
    } else if p < 0.05 {
        "*"
    } else if p < 0.1 {
        "."
    } else {
        ""
    }
}
pub fn legend() -> &'static str {
    if crate::textos::ingles() {
        "*** p < 0.001    ** p < 0.01    * p < 0.05    . p < 0.10"
    } else {
        "*** p < 0,001    ** p < 0,01    * p < 0,05    . p < 0,10"
    }
}
pub fn botones(app: &mut App, ui: &mut egui::Ui, scope: &str, build: impl Fn(&App) -> Tabla) {
    let scope = if crate::textos::ingles() {
        match scope {
            "página" => "page",
            "tabla" => "table",
            "resultado" => "result",
            _ => scope,
        }
    } else {
        scope
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::tema::meta(if crate::textos::ingles() {
            format!("Copy {scope}")
        } else {
            format!("Copiar {scope}")
        }));
        for target in ["Excel", "Word"] {
            if ui
                .button(target)
                .on_hover_text(if crate::textos::ingles() {
                    format!("Copy {scope} to paste in {target}")
                } else {
                    format!("Copiar {scope} para pegar en {target}")
                })
                .clicked()
            {
                let (html, text) = build(app).render(target == "Excel", &app.formato);
                if app.clipboard.is_none() {
                    app.clipboard = arboard::Clipboard::new().ok();
                }
                if app
                    .clipboard
                    .as_mut()
                    .is_some_and(|c| c.set_html(html, Some(text.clone())).is_ok())
                {
                    app.notificar(
                        &(if crate::textos::ingles() {
                            format!("Copy for {target} ready to paste")
                        } else {
                            format!("Copia para {target} lista para pegar")
                        }),
                    );
                } else {
                    ui.ctx().copy_text(text);
                    app.notificar(crate::textos::tr(
                        "Formato enriquecido no disponible. Se envió texto al portapapeles.",
                    ));
                }
            }
        }
    });
}

impl Tabla {
    fn comparacion(app: &App) -> Self {
        use crate::sesion::EstadoPaso;
        let mut rows = Vec::new();
        for paso in &app.doc.pasos {
            match &paso.op {
                Operacion::Supervivencia(_)
                | Operacion::Contraste(_)
                | Operacion::Par { .. }
                | Operacion::Resumir { .. } => {}
                Operacion::Calcular { operador, .. } if operador.is_model() => {}
                _ => continue,
            }
            let EstadoPaso::Vigente(step) = app.estado(&paso.id) else {
                continue;
            };
            let (n, excluded) = match &step {
                Step::Survival { survival: r, .. } => (r.n, r.missing),
                Step::Test { report, .. } => (report.n, report.missing),
                Step::Pair { n, missing, .. }
                | Step::Mean { n, missing, .. }
                | Step::Summary { n, missing, .. } => (*n, *missing),
                Step::Model { report, .. } => (report.validation as u64, report.excluded as u64),
                _ => continue,
            };
            let branch = app
                .doc
                .ancestros(&paso.id)
                .into_iter()
                .filter(|id| id != &paso.id)
                .filter_map(|id| app.doc.paso(&id))
                .filter(|p| !matches!(p.op, Operacion::Fuente))
                .map(|p| app.resumen(&p.id))
                .collect::<Vec<_>>()
                .join(" · ");
            let scope = if branch.is_empty() {
                crate::textos::tr("Tabla original").to_owned()
            } else {
                branch
            };
            let summary = app.resumen(&paso.id);
            let mut add = |name: &str, value: f64| {
                rows.push(vec![
                    Cell::Text(format!("{scope} · {summary}")),
                    Cell::Text(name.into()),
                    Cell::Number(value),
                    Cell::Number(n as f64),
                    Cell::Number(excluded as f64),
                ])
            };
            match step {
                Step::Survival { survival: r, .. } => {
                    for (k, v) in r.metrics() {
                        add(&k, v)
                    }
                }
                Step::Test { report, .. } => add("p", report.p),
                Step::Pair { value, .. } => add(catalogo::nombre(paso.op.id_catalogo()), value),
                Step::Mean { value, .. } => add(crate::textos::tr("Media"), value),
                Step::Summary { output, .. } => {
                    let name = catalogo::titulo_paso(&paso.op, &app.formato);
                    match output {
                        SummaryOutput::Count { value } => add(&name, value as f64),
                        SummaryOutput::Scalar { value } => add(&name, value),
                        SummaryOutput::Quartiles { q1, median, q3 } => {
                            add("Q1", q1);
                            add(crate::textos::tr("Mediana"), median);
                            add("Q3", q3);
                        }
                    }
                }
                Step::Model { report, .. } => {
                    let model = catalogo::titulo_paso(&paso.op, &app.formato);
                    if let Some(m) = &report.multiclass {
                        add(
                            &(if crate::textos::ingles() {
                                format!("{model} · Accuracy (%)")
                            } else {
                                format!("{model} · Acierto (%)")
                            }),
                            100. * m.accuracy,
                        );
                        add(
                            &(if crate::textos::ingles() {
                                format!("{model} · Log loss")
                            } else {
                                format!("{model} · Pérdida logarítmica")
                            }),
                            m.log_loss,
                        );
                    } else {
                        add(&format!("{model} · RMSE"), report.rmse);
                        add(&format!("{model} · MAE"), report.mae);
                    }
                    if let Some(v) = report.r_squared {
                        add(&format!("{model} · R²"), v);
                    }
                    if let Some(matrix) = report.confusion {
                        for (nombre, valor) in crate::formato::clasificacion(matrix) {
                            if let Some(v) = valor {
                                add(&format!("{nombre} (%)"), v);
                            }
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
        Self {
 title: crate::textos::tr("Comparación de resultados").into(),
 detail: crate::textos::tr("Solo resultados vigentes. En modelos, n corresponde a validación. En resúmenes, n indica valores válidos.").into(),
 headers: [crate::textos::tr("Rama y operación"),crate::textos::tr("Medida"),crate::textos::tr("Valor"),"n",crate::textos::tr("Ausentes")].map(str::to_owned).to_vec(),
 rows,
 }
    }
}

pub fn comparador(app: &mut App, ctx: &egui::Context) {
    let tabla = Tabla::comparacion(app);
    let response = egui::Modal::new(egui::Id::unique("comparador")).show(ctx, |ui| {
        ui.set_width((ctx.content_rect().width() - 60.0).clamp(240.0, 820.0));
        ui.heading(&tabla.title);
        ui.label(&tabla.detail);
        if tabla.rows.is_empty() {
            ui.label(crate::textos::tr(
                "Añade una medida o un modelo y espera a que termine el cálculo.",
            ));
        } else {
            let width = (ui.available_width() * 0.38).max(170.0);
            egui::ScrollArea::both()
                .max_height(ctx.content_rect().height() * 0.55)
                .show(ui, |ui| {
                    egui::Grid::new("comparacion")
                        .striped(true)
                        .spacing([14.0, 9.0])
                        .show(ui, |ui| {
                            for label in &tabla.headers {
                                ui.strong(label);
                            }
                            ui.end_row();
                            for row in &tabla.rows {
                                for (i, cell) in row.iter().enumerate() {
                                    match cell {
                                        Cell::Text(s) if i == 0 => {
                                            ui.add_sized([width, 20.0], egui::Label::new(s).wrap());
                                        }
                                        Cell::Text(s) => {
                                            ui.label(s);
                                        }
                                        Cell::Number(v) => {
                                            ui.monospace(app.formato.numero(*v));
                                        }
                                        Cell::Empty => {
                                            ui.label("");
                                        }
                                    }
                                }
                                ui.end_row();
                            }
                        });
                });
            botones(app, ui, "comparación", |_| tabla.clone());
        }
        if ui.button(crate::textos::tr("Cerrar")).clicked() {
            app.comparar = false;
        }
    });
    if response.should_close() {
        app.comparar = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vs_contract::Row;
    fn ejemplo() -> Tabla {
        Tabla::pagina(
            &Page {
                categories: Default::default(),
                revision: 1,
                node: "s".into(),
                total: 2,
                columns: vec!["Horas & días".into(), "=A1".into()],
                rows: vec![
                    Row {
                        id: 1,
                        cells: vec![Some(-2.123456789), None],
                    },
                    Row {
                        id: 2,
                        cells: vec![Some(3.5), Some(10.0)],
                    },
                ],
            },
            "Práctica <1>",
            0,
        )
    }

    #[test]
    fn resumen_con_precision_y_tabla_ancha() {
        let f = Formato::default();
        let summary = Tabla::resultado(
            &Step::Mean {
                id: "m".into(),
                n: 3,
                missing: 1,
                sum: 10.0,
                value: 10.0 / 3.0,
            },
            &Operacion::media("horas"),
            &f,
        );
        let (html, plain) = summary.render(true, &f);
        assert!(html.contains("horas") && plain.contains("Media\t3,3333333333333335"));
        assert!(summary.render(false, &f).0.contains("3,333333"));
        let wide = Tabla {
            title: "Datos".into(),
            detail: "Prueba".into(),
            headers: vec!["x".into(); 9],
            rows: vec![vec![Cell::Number(1.0); 9]],
        };
        assert_eq!(wide.render(false, &f).0.matches("<table ").count(), 1);
        assert_eq!(wide.render(true, &f).0.matches("<table ").count(), 1);
    }

    #[test]
    fn formatos_de_oficina() {
        let f = Formato::default();
        let (html, tsv) = ejemplo().render(true, &f);
        assert!(html.contains("x:num=\"-2.123456789\""));
        assert!(html.contains("Horas &amp; días"));
        assert_eq!(tsv, "Horas & días\t'=A1\r\n-2,123456789\t\r\n3,5\t10");
        let (html, plain) = ejemplo().render(false, &f);
        assert!(html.contains("Práctica &lt;1&gt;"));
        assert!(plain.contains("−2,123457"));
        assert_eq!(html.matches("<tr>").count(), 3);
    }

    #[test]
    #[ignore = "Requiere un servidor gráfico de pruebas aislado"]
    fn intercambio_html() {
        let mut clipboard = arboard::Clipboard::new().unwrap();
        for excel in [true, false] {
            let (html, plain) = ejemplo().render(excel, &Formato::default());
            clipboard
                .set_html(html.clone(), Some(plain.clone()))
                .unwrap();
            assert!(clipboard.get().html().unwrap().contains(&html));
            assert_eq!(clipboard.get_text().unwrap(), plain);
            if let Some(dir) = std::env::var_os("VS_OFFICE_TEST_DIR") {
                std::fs::write(
                    std::path::PathBuf::from(dir).join(if excel {
                        "excel.html"
                    } else {
                        "word.html"
                    }),
                    format!("<html><head><meta charset='utf-8'></head><body>{html}</body></html>"),
                )
                .unwrap();
            }
        }
    }
}
