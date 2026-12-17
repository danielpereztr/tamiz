use super::*;
use egui::{Align2, FontId, Sense, pos2, vec2};
use statrs::distribution::{ContinuousCDF, Normal, StudentsT};

pub(super) struct Curve {
    observed: f64,
    df: Option<f64>,
}

impl Curve {
    pub(super) fn new(q: &Hypothesis, r: &vs_contract::TestReport) -> Option<Self> {
        let (observed, df) = match q.kind {
            Student | Welch | OneT | PairedT => (r.statistic, Some(*r.df.first()?)),
            Pearson | Spearman => (r.standardized?, Some(*r.df.first()?)),
            MannWhitney | Wilcoxon | Proportions => (r.standardized?, None),
            _ => return None,
        };
        observed.is_finite().then_some(Self { observed, df })
    }

    fn shaded(&self, x: f64, tail: Tail) -> bool {
        match tail {
            Tail::Both => x.abs() >= self.observed.abs(),
            Tail::Less => x <= self.observed,
            Tail::Greater => x >= self.observed,
        }
    }

    pub(super) fn draw(
        &self,
        ui: &mut Ui,
        q: &Hypothesis,
        height: f32,
        f: crate::formato::Formato,
    ) {
        let prob = 1. - q.alpha / if q.tail == Tail::Both { 2. } else { 1. };
        let (name, critical) = if let Some(df) = self.df {
            let Ok(t) = StudentsT::new(0., 1., df) else {
                return;
            };
            ("t", t.inverse_cdf(prob))
        } else {
            ("z", Normal::standard().inverse_cdf(prob))
        };
        let limit = (critical * 1.35)
            .max(3.6)
            .max(self.observed.abs().min(6.) * 1.12)
            .min(9.);
        let obs = self.observed;
        let outside = obs.abs() > limit;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{name} = {}", f.compacto(obs)));
            ui.label(tema::meta(lang("bajo H₀", "under H₀")));
            ui.colored_label(
                tema::acento(),
                if outside {
                    lang("Cola fuera de escala", "Tail off scale")
                } else {
                    lang("Área azul = valor p", "Blue area = p-value")
                },
            );
            ui.colored_label(
                tema::cat_resumir(),
                format!(
                    "{} {}",
                    lang("Umbral", "Cutoff"),
                    match q.tail {
                        Tail::Both => format!("±{}", f.compacto(critical)),
                        Tail::Less => f.compacto(-critical),
                        Tail::Greater => f.compacto(critical),
                    }
                ),
            );
        });
        let (area, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let rect = area.shrink2(vec2(14., 19.));
        let pen = ui.painter();
        let x = |v: f64| rect.center().x + (v / limit) as f32 * rect.width() * 0.5;
        let point = |v: f64| {
            // Density relative to its peak, so no normalisation constant is needed.
            let ratio = match self.df {
                Some(df) => (-0.5 * (df + 1.) * (v * v / df).ln_1p()).exp(),
                None => (-0.5 * v * v).exp(),
            };
            pos2(x(v), rect.bottom() - rect.height() * ratio as f32)
        };
        let mut mesh = egui::Mesh::default();
        let mut line = Vec::new();
        let mut samples: Vec<_> = (0..=240).map(|i| limit * (i as f64 / 120. - 1.)).collect();
        samples.extend([obs, -obs].into_iter().filter(|v| v.abs() < limit));
        samples.sort_by(f64::total_cmp);
        for pair in samples.windows(2) {
            let a = point(pair[0]);
            let b = point(pair[1]);
            let (fill, base) = if self.shaded((pair[0] + pair[1]) * 0.5, q.tail) {
                (tema::acento_medio(), egui::Color32::from_rgb(204, 220, 252))
            } else {
                (tema::acento_suave(), tema::panel_hundido())
            };
            let i = mesh.vertices.len() as u32;
            mesh.colored_vertex(a, fill);
            mesh.colored_vertex(b, fill);
            mesh.colored_vertex(pos2(b.x, rect.bottom()), base);
            mesh.colored_vertex(pos2(a.x, rect.bottom()), base);
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i, i + 2, i + 3);
            line.push(a);
        }
        line.push(point(limit));
        pen.add(mesh);
        pen.add(egui::Shape::line(line, (2., tema::acento())));
        pen.hline(rect.x_range(), rect.bottom(), (1., tema::tenue()));
        // A thin baseline keeps the tails visible even below one pixel of density.
        let (a, b) = match q.tail {
            Tail::Both => (-obs.abs(), obs.abs()),
            Tail::Less => (obs, limit),
            Tail::Greater => (-limit, obs),
        };
        if a > -limit {
            pen.hline(
                rect.left()..=x(a.min(limit)),
                rect.bottom(),
                (3., tema::acento()),
            );
        }
        if b < limit {
            pen.hline(
                x(b.max(-limit))..=rect.right(),
                rect.bottom(),
                (3., tema::acento()),
            );
        }
        for v in [-critical, critical] {
            if v.abs() <= limit && (q.tail == Tail::Both || (q.tail == Tail::Less) == (v < 0.)) {
                let mut y = rect.bottom();
                while y > rect.top() {
                    pen.vline(
                        x(v),
                        (y - 5.).max(rect.top())..=y,
                        (1.5, tema::cat_resumir()),
                    );
                    y -= 8.;
                }
            }
        }
        let edge = limit.floor();
        for v in [-edge, 0., edge] {
            pen.text(
                pos2(x(v), rect.bottom() + 2.),
                Align2::CENTER_TOP,
                f.compacto(v),
                FontId::proportional(12.),
                tema::texto_suave(),
            );
        }
        let pos = point(obs.clamp(-limit, limit));
        pen.vline(pos.x, rect.y_range(), (1.5, tema::texto()));
        pen.circle_filled(pos, 6., tema::panel());
        pen.circle_filled(pos, 4., tema::texto());
        let label = if outside {
            lang("Fuera de escala", "Off scale")
        } else {
            lang("Observado", "Observed")
        };
        pen.text(
            pos2(
                pos.x.clamp(rect.left() + 40., rect.right() - 40.),
                rect.top() - 2.,
            ),
            Align2::CENTER_BOTTOM,
            label,
            FontId::proportional(12.),
            tema::texto(),
        );
        response.on_hover_text(lang("Si H₀ fuera cierta, el área azul representa la probabilidad de obtener un resultado tan extremo como el observado o más. El umbral depende de α. Se muestra una parte de las colas.","Under H₀, blue represents the probability of a result at least as extreme as observed. The cutoff depends on α. Only part of the tails is shown."));
    }
}

#[test]
fn areas() {
    let curve = Curve {
        observed: -1.,
        df: Some(38.),
    };
    for (tail, expected) in [
        (Tail::Both, [true, false, true]),
        (Tail::Less, [true, false, false]),
        (Tail::Greater, [false, true, true]),
    ] {
        assert_eq!([-2., 0., 2.].map(|x| curve.shaded(x, tail)), expected);
    }
}
