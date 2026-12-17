use super::tr;
use crate::tema;
use eframe::egui::{self, Color32, RichText, Stroke, Ui, vec2};
use std::time::{Duration, Instant};

pub(super) fn card(selected: bool) -> egui::Frame {
    egui::Frame::new()
        .inner_margin(12)
        .corner_radius(12)
        .stroke(Stroke::new(
            1.,
            if selected {
                tema::acento_medio()
            } else {
                tema::borde()
            },
        ))
        .fill(if selected {
            tema::acento_suave()
        } else {
            tema::panel()
        })
}
pub(super) fn action(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
        .fill(Color32::from_rgb(46, 81, 201))
        .stroke(Stroke::NONE)
        .corner_radius(9)
        .min_size(vec2(82., 32.))
}
pub(super) fn link(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(tema::acento_hover())).frame(false)
}
pub(super) fn mark(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(58., 44.), egui::Sense::hover());
    let p = ui.painter();
    let a = r.left_top() + vec2(8., 30.);
    let b = a + vec2(20., -21.);
    let c = b + vec2(20., 14.);
    for pair in [[a, b], [b, c]] {
        p.line_segment(pair, Stroke::new(2., tema::acento_medio()));
    }
    for (pt, col) in [
        (a, tema::cat_filtrar()),
        (b, tema::cat_transformar()),
        (c, tema::acento()),
    ] {
        p.circle_filled(pt, 8., tema::tinte(col));
        p.circle_filled(pt, 4., col);
    }
}
pub(super) fn waiting(ui: &mut Ui, start: Instant, manual: bool, interpreting: bool) {
    let elapsed = start.elapsed();
    let time = elapsed.as_secs_f32();
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(38., 22.), egui::Sense::hover());
        for i in 0..5 {
            let phase = (time * 5. - i as f32 * 0.86).sin() * 0.5 + 0.5;
            let center = r.left_center() + vec2(3. + i as f32 * 7., 0.);
            let dy = vec2(0., 2. + phase * 6.);
            ui.painter().line_segment(
                [center - dy, center + dy],
                Stroke::new(
                    3.,
                    tema::acento().lerp_to_gamma(tema::cat_transformar(), phase),
                ),
            );
        }
        ui.colored_label(
            tema::texto_suave(),
            if manual {
                tr("Esperando a Claude", "Waiting for Claude")
            } else if interpreting {
                tr("Interpretando resultados", "Interpreting results")
            } else {
                tr("Preparando respuesta", "Preparing response")
            },
        );
        ui.label(tema::meta(format!("{} s", elapsed.as_secs())));
    });
    ui.ctx().request_repaint_after(Duration::from_millis(32));
}
pub(super) fn preview(ui: &mut Ui, script: &str, started: Instant) -> bool {
    let steps: Vec<_> = script
        .lines()
        .map(str::trim)
        .filter(|s| !s.starts_with('#') && !s.is_empty())
        .collect();
    let t = started.elapsed().as_secs_f32();
    let mut review = false;
    ui.add_space(6.);
    card(false).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(tema::seccion(tr("Propuesta", "Proposal")));
        ui.add_space(4.);
        for (i, line) in steps.iter().take(4).enumerate() {
            let opacity = ((t - i as f32 * 0.09) / 0.2).clamp(0., 1.);
            if opacity < 1. {
                ui.ctx().request_repaint();
            }
            ui.horizontal(|ui| {
                ui.set_opacity(opacity);
                let (r, _) = ui.allocate_exact_size(vec2(16., 22.), egui::Sense::hover());
                let p = ui.painter();
                if i > 0 {
                    p.line_segment(
                        [r.center() - vec2(0., 17.), r.center()],
                        Stroke::new(1.5, tema::borde_fuerte()),
                    );
                }
                if i + 1 < steps.len().min(4) {
                    p.line_segment(
                        [r.center(), r.center() + vec2(0., 17.)],
                        Stroke::new(1.5, tema::borde_fuerte()),
                    );
                }
                p.circle_filled(r.center(), 5., tema::cat_transformar());
                ui.add(egui::Label::new(RichText::new(*line).monospace()).truncate())
                    .on_hover_text(*line);
            });
        }
        if steps.len() > 4 {
            ui.small(format!("+ {}", steps.len() - 4));
        }
        ui.add_space(6.);
        review = ui
            .add_sized(
                [ui.available_width(), 32.],
                action(tr("Revisar pasos", "Review steps")),
            )
            .clicked();
    });
    review
}
