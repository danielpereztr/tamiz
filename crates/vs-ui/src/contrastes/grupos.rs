use super::*;
use crate::formato::Formato;
use egui::{Align2, FontId, Rect, Sense, pos2, vec2};
use vs_contract::{GroupPlot, TestReport};

pub(super) fn draw(
    ui: &mut Ui,
    q: &Hypothesis,
    r: &TestReport,
    [lo, hi]: [f64; 2],
    plots: &[GroupPlot],
    height: f32,
    f: Formato,
) {
    let median = matches!(q.kind, MannWhitney | KruskalWallis);
    let summary = if median {
        lang("mediana", "median")
    } else {
        lang("media", "mean")
    };
    let label = if matches!(plots.first(), Some(GroupPlot::Points(_))) {
        lang("Observaciones", "Observations")
    } else {
        lang("Frecuencia relativa", "Relative frequency")
    };
    ui.strong(format!("{label} · {}", q.x));
    let row = ((height - 20.) / plots.len() as f32).clamp(44., 85.);
    let max = plots
        .iter()
        .zip(&r.groups)
        .map(|(d, g)| match d {
            GroupPlot::Counts(b) => *b.iter().max().unwrap_or(&0) as f32 / g.1 as f32,
            _ => 0.,
        })
        .fold(0., f32::max);
    let width = ui.available_width();
    for (i, (d, (name, n, center))) in plots.iter().zip(&r.groups).enumerate() {
        let (a, res) = ui.allocate_exact_size(vec2(width, row), Sense::hover());
        if !ui.is_rect_visible(a) {
            continue;
        }
        let pen = ui.painter();
        let col = if i % 2 == 0 {
            tema::acento_hover()
        } else {
            tema::cat_filtrar()
        };
        let rect = Rect::from_min_max(a.min + vec2(10., 21.), a.max - vec2(10., 3.));
        let at = |v: f64| {
            rect.left()
                + rect.width()
                    * if hi > lo {
                        ((v - lo) / (hi - lo)) as f32
                    } else {
                        0.5
                    }
        };
        let title = format!("{name}  ·  n = {n}");
        let right = pen.text(
            a.right_top(),
            Align2::RIGHT_TOP,
            format!("{summary}  {}", f.compacto(*center)),
            FontId::proportional(13.),
            col,
        );
        pen.with_clip_rect(Rect::from_min_max(
            a.min,
            pos2(right.left() - 4., a.bottom()),
        ))
        .text(
            a.left_top(),
            Align2::LEFT_TOP,
            &title,
            FontId::proportional(13.),
            tema::texto(),
        );
        pen.rect_filled(
            rect.expand2(vec2(8., 0.)),
            5.,
            tema::tinte(col).lerp_to_gamma(tema::panel(), 0.44),
        );
        let x = at(*center);
        pen.vline(x, rect.y_range(), (1.5, tema::texto()));
        let mut tip = title;
        match d {
            GroupPlot::Points(values) => {
                // Keep x exact. Stack neighbouring points vertically, independent of input order.
                let mut ordered = values.clone();
                ordered.sort_by(f64::total_cmp);
                let mut lanes = vec![f32::NEG_INFINITY; ((rect.height() / 7.) as usize).max(1)];
                for v in ordered {
                    let x = at(v);
                    let lane = lanes
                        .iter()
                        .position(|last| x - last >= 7.)
                        .unwrap_or_else(|| {
                            lanes
                                .iter()
                                .enumerate()
                                .min_by(|a, b| a.1.total_cmp(b.1))
                                .unwrap()
                                .0
                        });
                    lanes[lane] = x;
                    let pt = pos2(x, rect.bottom() - 4. - lane as f32 * 7.);
                    pen.circle_filled(pt, 3.2, col);
                    if res.hover_pos().is_some_and(|p| p.distance(pt) < 5.) {
                        let count = values.iter().filter(|&&w| w == v).count();
                        tip = format!("{name} · {} = {}  (n = {count})", q.x, f.numero(v));
                    }
                }
            }
            GroupPlot::Counts(bins) => {
                let step = rect.width() / bins.len() as f32;
                for (j, &count) in bins.iter().enumerate() {
                    let left = rect.left() + j as f32 * step;
                    let frac = count as f32 / *n as f32;
                    let h = rect.height() * frac / max;
                    if count > 0 {
                        pen.rect_filled(
                            Rect::from_min_max(
                                pos2(left, rect.bottom() - h),
                                pos2(left + step - 1., rect.bottom()),
                            ),
                            1.,
                            col,
                        );
                    }
                    if res
                        .hover_pos()
                        .is_some_and(|p| p.x >= left && p.x < left + step)
                    {
                        let edge =
                            |j: usize| f.compacto(lo + (hi - lo) * j as f64 / bins.len() as f64);
                        tip = format!(
                            "{name} · {} – {} · n = {count} ({} %)",
                            edge(j),
                            edge(j + 1),
                            f.compacto(frac as f64 * 100.)
                        );
                    }
                }
            }
        }
        if matches!(d, GroupPlot::Counts(_)) {
            pen.vline(x, rect.y_range(), (3.5, tema::panel()));
            pen.vline(x, rect.y_range(), (1.5, tema::texto()));
        }
        pen.hline(x - 3. ..=x + 3., rect.top(), (2., tema::texto()));
        res.on_hover_text(tip);
    }
    let (a, _) = ui.allocate_exact_size(vec2(width, 16.), Sense::hover());
    for (p, align, value) in [
        (a.left_top(), Align2::LEFT_TOP, lo),
        (a.center_top(), Align2::CENTER_TOP, lo / 2. + hi / 2.),
        (a.right_top(), Align2::RIGHT_TOP, hi),
    ] {
        ui.painter().text(
            p,
            align,
            f.compacto(value),
            FontId::proportional(12.),
            tema::texto_suave(),
        );
    }
}

pub(super) fn effect(
    ui: &mut Ui,
    q: &Hypothesis,
    r: &TestReport,
    (v, [lo, hi]): (f64, [f64; 2]),
    height: f32,
    f: Formato,
) {
    let title = match r.groups.as_slice() {
        [a, b] => format!("{} − {}", a.0, b.0),
        _ if q.kind == PairedT => format!("{} − {}", q.x, q.y),
        _ => q.x.clone(),
    };
    ui.strong(format!("{} · {title}", target(q.kind)));
    let (area, res) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let pen = ui.painter();
    let low = lo.min(q.null);
    let high = hi.max(q.null);
    let at = |x: f64| {
        area.left()
            + 44.
            + (area.width() - 88.) * ((x - low) / (high - low).max(f64::MIN_POSITIVE)) as f32
    };
    let y = area.center().y;
    let col = tema::cat_transformar();
    pen.text(
        area.center_top(),
        Align2::CENTER_TOP,
        f.compacto(v),
        FontId::proportional(21.),
        col,
    );
    pen.hline(area.x_range(), y, (1., tema::borde()));
    pen.rect_filled(
        Rect::from_min_max(pos2(at(lo), y - 9.), pos2(at(hi), y + 9.)),
        4.,
        tema::tinte(col),
    );
    pen.vline(at(q.null), y - 17. ..=y + 17., (2., tema::cat_resumir()));
    pen.text(
        pos2(at(q.null), y + 18.),
        Align2::CENTER_TOP,
        format!("H₀ = {}", f.compacto(q.null)),
        FontId::proportional(12.),
        tema::cat_resumir(),
    );
    pen.hline(at(lo)..=at(hi), y, (2., col));
    for x in [lo, hi] {
        pen.vline(at(x), y - 6. ..=y + 6., (2., col));
    }
    pen.circle_filled(pos2(at(v), y), 7., tema::panel());
    pen.circle_filled(pos2(at(v), y), 5., col);
    let ci = lang("IC bilateral", "Two-sided CI");
    pen.text(
        area.center_bottom(),
        Align2::CENTER_BOTTOM,
        format!(
            "{ci} {:.0} %   [{}, {}]",
            100. * (1. - q.alpha),
            f.compacto(lo),
            f.compacto(hi)
        ),
        FontId::proportional(13.),
        tema::texto(),
    );
    res.on_hover_text(lang("El punto es la estimación. La línea morada es el intervalo de confianza bilateral. La marca naranja indica la referencia de H₀.","The dot is the estimate. Purple shows the two-sided confidence interval. Orange marks the null reference."));
}
