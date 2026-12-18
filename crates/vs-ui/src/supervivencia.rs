use crate::{tema, textos::ingles};
use eframe::egui::{self, Align2, Color32, Stroke, Ui, pos2, vec2};
use vs_contract::{Survival, SurvivalMethod::*, SurvivalReport};
fn tr(es: &'static str, en: &'static str) -> &'static str {
    if ingles() { en } else { es }
}
pub fn color() -> Color32 {
    tema::tono(Color32::from_rgb(0, 115, 105))
}
pub fn time() -> &'static str {
    tr("Tiempo", "Time")
}
pub fn event() -> &'static str {
    tr("Evento", "Event")
}
pub fn family() -> &'static str {
    tr("Supervivencia", "Survival")
}
pub fn key(q: &Survival) -> &'static str {
    match q.method {
        KaplanMeier => "km",
        LogRank(_) => "logrank",
        Cox(_) => "cox",
    }
}
pub fn title(id: &str) -> &'static str {
    match id {
        "km" => "Kaplan–Meier",
        "cox" => tr("Regresión de Cox", "Cox regression"),
        _ => "Log-rank",
    }
}
pub fn help(id: &str) -> &'static str {
    match id {
        "km" => tr(
            "Estima la probabilidad de seguir sin el evento.",
            "Estimate event-free survival over time.",
        ),
        "cox" => tr(
            "Estima el riesgo instantáneo ajustado por varias variables.",
            "Estimate adjusted hazard ratios.",
        ),
        _ => tr(
            "Compara las curvas de dos grupos.",
            "Compare survival curves for two groups.",
        ),
    }
}
pub fn error(code: &str) -> &'static str {
    match code {
        "SURVIVAL_GROUPS" => tr(
            "Elige una variable con exactamente dos grupos.",
            "Choose a variable with exactly two groups.",
        ),
        "SURVIVAL_CODE" => tr(
            "Tiempo >= 0. Marca 1 para evento y 0 para censura.",
            "Time >= 0. Use 1 for event and 0 for censoring.",
        ),
        "SURVIVAL_EMPTY" => tr("No hay filas completas.", "No complete rows."),
        "SURVIVAL_VARIANCE" => tr(
            "No hay eventos con información para comparar los grupos.",
            "No informative events for group comparison.",
        ),
        "COX_SIZE" => tr("Elige de 1 a 12 covariables.", "Choose 1 to 12 covariates."),
        _ => tr(
            "Cox no pudo estimarse. Revisa los eventos, las variables constantes o redundantes y la separación de grupos.",
            "Cox fit failed. Check events, constant or redundant variables and group separation.",
        ),
    }
}
pub fn explain(ui: &mut Ui, id: &str) {
    ui.heading(title(id));
    ui.label(help(id));
    ui.separator();
    ui.label(tr("Una fila por persona. Si el seguimiento acaba en el mes 8 sin evento, introduce tiempo 8 y evento 0. Esa persona cuenta hasta el mes 8. La censura debe ser independiente del pronóstico dadas las variables del modelo.","One row per person. Follow-up ending at month 8 without an event means time 8 and event 0. That person contributes until month 8. Censoring should be independent of prognosis given model variables."));
    ui.label(match id{
"cox"=>tr("Un HR de 1,20 indica una tasa instantánea un 20 % mayor por unidad, manteniendo las otras variables fijas. El modelo supone riesgos proporcionales en el tiempo y efectos lineales sobre el logaritmo del riesgo. Empates por Efron e intervalos de Wald.","HR 1.20 means a 20% higher hazard per unit with other variables fixed. Assumes proportional hazards over time and linear effects on log hazard. Efron ties and Wald intervals."),
_=>tr("Cada escalón representa eventos. Las marcas indican censura. La mediana es el primer tiempo con supervivencia <= 50 %. La media restringida (RMST) es el área bajo la curva hasta el tiempo indicado. Log-rank contrasta la igualdad de curvas y puede perder potencia si se cruzan.","Steps indicate events and marks indicate censoring. Median is the first time survival reaches 50% or less. Restricted mean (RMST) is area under the curve to the specified time. Log-rank tests equality of curves and may lose power if they cross.")});
}
pub fn config(ui: &mut Ui, q: &mut Survival, nums: Vec<String>, all: Vec<String>) {
    ui.label(help(key(q)));
    ui.label(tema::meta(error("SURVIVAL_CODE")));
    let select = |ui: &mut Ui, label: &str, v: &mut String, cols: &[String]| {
        ui.label(tema::seccion(label));
        egui::ComboBox::from_id_salt(label)
            .width(ui.available_width())
            .selected_text(if v.is_empty() { "—" } else { v.as_str() })
            .show_ui(ui, |ui| {
                ui.selectable_value(v, String::new(), "—");
                for x in cols {
                    ui.selectable_value(v, x.clone(), x);
                }
            });
    };
    select(ui, time(), &mut q.time, &nums);
    select(ui, event(), &mut q.event, &nums);
    match &mut q.method {
        LogRank(g) => select(ui, crate::textos::tr("Grupo"), g, &all),
        Cox(xs) => {
            ui.label(tema::seccion(tr("Covariables", "Covariates")));
            for x in nums {
                if x == q.time || x == q.event {
                    xs.retain(|v| v != &x);
                    continue;
                }
                let mut yes = xs.contains(&x);
                if ui
                    .add_enabled(yes || xs.len() < 12, egui::Checkbox::new(&mut yes, &x))
                    .changed()
                {
                    if yes {
                        xs.push(x)
                    } else {
                        xs.retain(|v| v != &x)
                    }
                }
            }
        }
        _ => {}
    }
    if q.columns()
        .iter()
        .any(|x| !x.is_empty() && q.columns().iter().filter(|y| y == &x).count() > 1)
    {
        ui.colored_label(
            tema::aviso(),
            tr("Usa columnas distintas.", "Choose distinct columns."),
        );
    }
}
pub fn stat(r: &SurvivalReport) -> String {
    if let Some(v) = r.log_rank {
        return crate::contrastes::p(v);
    }
    if let Some(v) = r.concordance {
        return format!("C = {v:.3}");
    }
    if let Some(t) = r.terms.first() {
        return if r.terms.len() == 1 {
            format!("HR {:.3}", t.ratio)
        } else {
            format!("{} HR", r.terms.len())
        };
    }
    format!("{} {}", r.events, tr("eventos", "events"))
}
fn ink(i: usize) -> Color32 {
    if i == 0 {
        color()
    } else {
        tema::tono(Color32::from_rgb(112, 67, 182))
    }
}
pub fn report(ui: &mut Ui, q: &Survival, r: &SurvivalReport) {
    let height = (ui.available_height() - 132. - r.curves.len() as f32 * 39.).clamp(67., 205.);
    egui::ScrollArea::both()
        .id_salt(key(q))
        .show(ui, |ui| draw(ui, q, r, height));
}
fn draw(ui: &mut Ui, q: &Survival, r: &SurvivalReport, height: f32) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(title(key(q)));
        ui.separator();
        ui.label(format!(
            "n = {}    ·    {} {}    ·    {} {}    ·    {} {}",
            r.n,
            r.events,
            tr("eventos", "events"),
            r.n - r.events,
            tr("censuras", "censored"),
            r.missing,
            tr("excluidos", "excluded")
        ));
        if let Some(v)=r.concordance{
ui.separator();ui.strong(format!("C = {v:.3} · {}",tr("ajuste","in-sample"))).on_hover_text(tr("C de Harrell. Fracción de pares comparables ordenados correctamente, con medio punto por empate. Evaluado en los mismos datos.","Harrell’s C. Fraction of comparable pairs ranked correctly, with half credit for ties. Evaluated on the training data."));}
        if let Some(v) = r.log_rank {
            ui.separator();
            ui.strong(crate::contrastes::p(v));
        }
    });
    if !r.terms.is_empty() {
        ui.label(tema::meta(tr(
            "HR por unidad · IC 95 % · La línea vertical indica HR = 1 · Empates de Efron",
            "HR per unit · 95% CI · Vertical line at HR = 1 · Efron ties",
        )));
        let span = r
            .terms
            .iter()
            .flat_map(|t| [t.lower.ln().abs(), t.upper.ln().abs()])
            .fold(0.01, f64::max);
        egui::Grid::new("cox")
            .striped(true)
            .spacing([16., 6.])
            .show(ui, |ui| {
                for s in [
                    tr("Variable", "Term"),
                    tr("Efecto · escala log", "Effect · log scale"),
                    "HR",
                    "95% CI",
                    "Beta",
                    "SE",
                    "p",
                ] {
                    ui.strong(s);
                }
                ui.end_row();
                for t in &r.terms {
                    ui.label(&t.name);
                    let (rect, _) = ui.allocate_exact_size(vec2(202., 21.), egui::Sense::hover());
                    let at = |v: f64| rect.center() + vec2((96. * v.ln() / span) as f32, 0.);
                    let painter = ui.painter();
                    painter.vline(
                        rect.center().x,
                        rect.y_range(),
                        Stroke::new(1., tema::texto_suave()),
                    );
                    let col = if t.lower > 1. || t.upper < 1. {
                        color()
                    } else {
                        tema::texto_suave()
                    };
                    painter.line_segment([at(t.lower), at(t.upper)], Stroke::new(2., col));
                    painter.circle_filled(at(t.ratio), 4., col);
                    ui.strong(format!("{:.3}", t.ratio));
                    ui.monospace(format!("{:.3} – {:.3}", t.lower, t.upper));
                    ui.monospace(format!("{:.4}", t.beta));
                    ui.monospace(format!("{:.4}", t.se));
                    ui.label(format!(
                        "{} {}",
                        crate::contrastes::p(t.p),
                        crate::copiar::stars(t.p)
                    ));
                    ui.end_row();
                }
            });
        ui.label(tr(
            "El ajuste supone riesgos proporcionales. Una asociación no demuestra causalidad.",
            "Assumes proportional hazards. Association does not establish causality.",
        ));
        if r.events < 10 * r.terms.len() as u64 {
            ui.colored_label(
                tema::aviso(),
                tr(
                    "Pocos eventos por variable. Las estimaciones pueden ser inestables.",
                    "Few events per covariate. Estimates may be unstable.",
                ),
            );
        }
        return;
    }
    let end = r
        .curves
        .iter()
        .map(|g| g.points.last().unwrap().time)
        .fold(0., f64::max);
    let width = ui.available_width().clamp(480., 980.);
    for (i, g) in r.curves.iter().enumerate() {
        ui.colored_label(
            ink(i),
            format!(
                "{}    n = {}    ·    {} {}    ·    {} {}    ·    RMST {:.2}  (t = {})",
                g.name,
                g.n,
                g.events,
                tr("eventos", "events"),
                tr("Mediana", "Median"),
                g.median.map_or_else(
                    || tr("no alcanzada", "not reached").into(),
                    |v| v.to_string()
                ),
                g.rmst,
                r.horizon
            ),
        );
    }
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, height + 46. + 19. * r.curves.len() as f32),
        egui::Sense::hover(),
    );
    let paint = ui.painter();
    let x = |t: f64| rect.left() + 64. + (width - 92.) * (t / end.max(f64::MIN_POSITIVE)) as f32;
    let y = |v: f64| rect.top() + 8. + height * (1. - v) as f32;
    let label = |a, b, s: String, c| {
        paint.text(
            pos2(a, b),
            Align2::CENTER_CENTER,
            s,
            egui::FontId::proportional(12.),
            c,
        );
    };
    for v in [0., 0.5, 1.] {
        paint.hline(x(0.)..=x(end), y(v), Stroke::new(1., tema::borde()));
        label(
            rect.left() + 26.,
            y(v),
            format!("{}%", v * 100.),
            tema::texto_suave(),
        );
    }
    label(
        rect.left() + 27.,
        y(0.) + 18.,
        q.time.chars().take(7).collect(),
        tema::texto_suave(),
    );
    label(
        rect.left() + 27.,
        y(0.) + 39.,
        tr("Riesgo", "At risk").into(),
        tema::texto_suave(),
    );
    for j in 0..=if end > 0. { 4 } else { 0 } {
        let t = end * (j as f64 / 4.);
        label(x(t), y(0.) + 18., format!("{t:.2}"), tema::texto());
        for (i, g) in r.curves.iter().enumerate() {
            let idx = g.points.partition_point(|p| p.time < t);
            if let Some(pt) = g.points.get(idx) {
                label(
                    x(t),
                    y(0.) + 39. + i as f32 * 19.,
                    pt.risk.to_string(),
                    ink(i),
                )
            }
        }
    }
    for (i, g) in r.curves.iter().enumerate() {
        let mut last = pos2(x(0.), y(1.));
        let mut path = vec![last];
        let mut last_tick = -10.;
        for pt in &g.points {
            let next = pos2(x(pt.time), y(pt.probability));
            if pt.events > 0 || pt.time == g.points.last().unwrap().time {
                if next.x - last.x < 0.25 && path.len() > 2 {
                    path.pop();
                    path.push(next);
                } else {
                    path.push(pos2(next.x, last.y));
                    path.push(next);
                }
                last = next;
            }
            if pt.censored > 0 && next.x - last_tick > 1. {
                last_tick = next.x;
                paint.vline(next.x, next.y - 4.0..=next.y + 4., Stroke::new(1., ink(i)));
            }
        }
        paint.add(egui::Shape::line(path, Stroke::new(2., ink(i))));
    }
    if let Some(pos) = response.hover_pos()
        && pos.x >= x(0.)
        && pos.x <= x(end)
    {
        let t = end * ((pos.x - x(0.)) / (width - 92.)) as f64;
        paint.vline(pos.x, y(1.)..=y(0.), Stroke::new(1., tema::texto_suave()));
        response.on_hover_ui(|ui| {
            ui.label(format!("{} = {t:.2}", q.time));
            for (i, g) in r.curves.iter().enumerate() {
                if t > g.points.last().unwrap().time {
                    continue;
                }
                let idx = g.points.partition_point(|p| p.time <= t);
                let (s, l, u) = if idx == 0 {
                    (1., 1., 1.)
                } else {
                    let p = &g.points[idx - 1];
                    (p.probability, p.lower, p.upper)
                };
                ui.colored_label(
                    ink(i),
                    format!(
                        "{}   {:.1}%   [95% CI  {:.1} – {:.1}%]",
                        g.name,
                        s * 100.,
                        l * 100.,
                        u * 100.
                    ),
                );
            }
        });
    }
    ui.label(tema::meta(format!(
        "{} · {}",
        q.time,
        tr(
            "Marcas de censura · Debajo, personas en riesgo · Pasa el puntero para ver el IC 95 %",
            "Censor ticks · Numbers at risk below · Hover for 95% CI"
        )
    )));
}
