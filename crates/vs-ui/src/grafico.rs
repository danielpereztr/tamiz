//! Selección por identificador original, independiente de orden y filtros.
use crate::{formato::Formato, tema};
use eframe::egui::{self, Align2, FontId, Stroke, pos2, vec2};
use vs_contract::{Condicion, Page};

#[derive(Default)]
pub struct Grafico {
    pub abierto: bool,
    pub fila: Option<u64>,
    pub centrar: bool,
    x: Option<usize>,
    y: usize,
}

fn normalizar(v: f64, min: f64, max: f64) -> f32 {
    if min == max {
        return 0.5;
    }
    let escala = min.abs().max(max.abs());
    ((v / escala - min / escala) / (max / escala - min / escala)) as f32
}

impl Grafico {
    pub fn abrir(&mut self, p: &Page, col: Option<&str>) {
        let Some(last) = (0..p.columns.len())
            .rev()
            .find(|i| !p.categories.contains_key(i))
        else {
            return;
        };
        self.y = col
            .and_then(|s| p.columns.iter().position(|c| c == s))
            .filter(|i| !p.categories.contains_key(i))
            .unwrap_or(last);
        self.fila = self.fila.filter(|id| p.rows.iter().any(|r| r.id == *id));
        self.x = None;
        self.abierto = true;
    }
    pub fn mostrar(
        &mut self,
        ctx: &egui::Context,
        p: &Page,
        f: &Formato,
        filtro: Option<(&str, Condicion)>,
    ) {
        if !self.abierto {
            return;
        }
        let modal = egui::Modal::new(egui::Id::unique("grafico")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 50.).clamp(200., 760.));
            ui.horizontal(|ui| {
                ui.heading(crate::textos::tr("Observaciones de esta página"));
                if ui.button(crate::textos::tr("Cerrar")).clicked() {
                    self.abierto = false;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("X");
                egui::ComboBox::from_id_salt("x")
                    .selected_text(
                        self.x
                            .map_or(crate::textos::tr("Fila original"), |i| &p.columns[i]),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.x, None, crate::textos::tr("Fila original"));
                        for (i, c) in p.columns.iter().enumerate() {
                            if p.categories.contains_key(&i) {
                                continue;
                            }
                            ui.selectable_value(&mut self.x, Some(i), c);
                        }
                    })
                    .response
                    .widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::ComboBox,
                            true,
                            crate::textos::tr("Eje X"),
                        )
                    });
                ui.label("Y");
                egui::ComboBox::from_id_salt("y")
                    .selected_text(&p.columns[self.y])
                    .show_ui(ui, |ui| {
                        for (i, c) in p.columns.iter().enumerate() {
                            if p.categories.contains_key(&i) {
                                continue;
                            }
                            ui.selectable_value(&mut self.y, i, c);
                        }
                    })
                    .response
                    .widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::ComboBox,
                            true,
                            crate::textos::tr("Eje Y"),
                        )
                    });
            });
            let regla = filtro
                .filter(|(nombre, _)| p.columns[self.y] == *nombre)
                .map(|(_, c)| c);
            if let Some(c) = regla {
                ui.horizontal_wrapped(|ui| {
                    let (marca, _) = ui.allocate_exact_size(vec2(10., 12.), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(marca.center(), 4., tema::acento());
                    ui.colored_label(tema::acento(), crate::textos::tr("Incluida"));
                    ui.colored_label(tema::aviso(), crate::textos::tr("× Excluida"));
                    ui.label(crate::catalogo::texto_condicion(&p.columns[self.y], c, f));
                });
            }
            let puntos: Vec<_> = p
                .rows
                .iter()
                .filter_map(|r| {
                    Some((
                        r.id,
                        self.x.map_or(Some(r.id as f64), |i| r.cells[i])?,
                        r.cells[self.y]?,
                    ))
                })
                .collect();
            ui.label(tema::meta(if crate::textos::ingles() {
                format!(
                    "{} of {} visible rows · {} missing an axis value",
                    puntos.len(),
                    p.rows.len(),
                    p.rows.len() - puntos.len()
                )
            } else {
                format!(
                    "{} de {} filas visibles · {} sin dato en los ejes",
                    puntos.len(),
                    p.rows.len(),
                    p.rows.len() - puntos.len()
                )
            }));
            if puntos.is_empty() {
                ui.label(crate::textos::tr("Elige otra columna para ver puntos."));
                return;
            }
            let bounds = |axis: fn(&(u64, f64, f64)) -> f64| {
                puntos
                    .iter()
                    .map(axis)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                        (a.min(v), b.max(v))
                    })
            };
            let (xmin, xmax) = bounds(|r| r.1);
            let (ymin, ymax) = bounds(|r| r.2);
            let (r, response) = ui.allocate_exact_size(
                vec2(
                    ui.available_width(),
                    (ctx.content_rect().height() - 216.).clamp(82., 350.),
                ),
                egui::Sense::click(),
            );
            let plot = egui::Rect::from_min_max(r.min + vec2(80., 12.), r.max - vec2(32., 24.));
            let painter = ui.painter();
            let label = |pos, align, v| {
                painter.text(
                    pos,
                    align,
                    if f.numero(v).chars().count() > 10 {
                        format!("{v:.2e}")
                    } else {
                        f.numero(v)
                    },
                    FontId::monospace(11.),
                    tema::texto_suave(),
                );
            };
            let divisiones = if plot.height() > 120. { 4 } else { 1 };
            for i in 0..=divisiones {
                let t = i as f64 / divisiones as f64;
                let y = plot.bottom() - plot.height() * t as f32;
                if ymin != ymax {
                    painter.hline(plot.x_range(), y, Stroke::new(1., tema::borde()));
                    label(
                        pos2(plot.left() - 6., y),
                        Align2::RIGHT_CENTER,
                        ymin * (1. - t) + ymax * t,
                    );
                }
            }
            if ymin == ymax {
                label(
                    plot.left_center() - vec2(6., 0.),
                    Align2::RIGHT_CENTER,
                    ymin,
                );
            }
            if xmin == xmax {
                label(
                    plot.center_bottom() + vec2(0., 6.),
                    Align2::CENTER_TOP,
                    xmin,
                );
            } else {
                label(plot.left_bottom() + vec2(0., 6.), Align2::LEFT_TOP, xmin);
                label(plot.right_bottom() + vec2(0., 6.), Align2::RIGHT_TOP, xmax);
            }
            let umbral = |valor: f64| {
                if (ymin..=ymax).contains(&valor) {
                    let y = plot.bottom() - plot.height() * normalizar(valor, ymin, ymax);
                    painter.hline(plot.x_range(), y, Stroke::new(1.5, tema::aviso()));
                }
            };
            match regla {
                Some(Condicion::Comparar(_, n)) => umbral(n),
                Some(Condicion::Entre(a, b)) => {
                    umbral(a);
                    umbral(b);
                }
                _ => {}
            }
            let mut cerca = None;
            let mut distancia = 12.;
            for &(id, x, y) in &puntos {
                let pos = pos2(
                    plot.left() + plot.width() * normalizar(x, xmin, xmax),
                    plot.bottom() - plot.height() * normalizar(y, ymin, ymax),
                );
                if let Some(mouse) = response.hover_pos()
                    && pos.distance(mouse) < distancia
                {
                    distancia = pos.distance(mouse);
                    cerca = Some(id);
                }
                if regla.is_some_and(|c| c.evaluar(Some(y)) == Some(false)) {
                    for delta in [vec2(4., 4.), vec2(4., -4.)] {
                        painter.line_segment(
                            [pos - delta, pos + delta],
                            Stroke::new(2., tema::aviso()),
                        );
                    }
                } else {
                    painter.circle_filled(pos, 4., tema::acento());
                }
                if self.fila == Some(id) {
                    painter.circle_stroke(pos, 8., Stroke::new(2., tema::aviso()));
                }
            }
            if response.clicked() && cerca.is_some() {
                self.fila = cerca;
            }
            if let Some((id, x, y)) = puntos.iter().find(|r| Some(r.0) == cerca.or(self.fila)) {
                ui.monospace(if crate::textos::ingles() {
                    format!("Row {id} X = {} Y = {}", f.numero(*x), f.numero(*y))
                } else {
                    format!(
                        "Fila {id}     X = {}     Y = {}",
                        f.numero(*x),
                        f.numero(*y)
                    )
                });
            } else {
                ui.label(crate::textos::tr(
                    "Selecciona un punto para localizarlo en la tabla.",
                ));
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("fila")
                    .selected_text(self.fila.map_or(
                        crate::textos::tr("Seleccionar fila").into(),
                        |id| {
                            if crate::textos::ingles() {
                                format!("Row {id}")
                            } else {
                                format!("Fila {id}")
                            }
                        },
                    ))
                    .show_ui(ui, |ui| {
                        for (id, _, _) in &puntos {
                            ui.selectable_value(
                                &mut self.fila,
                                Some(*id),
                                if crate::textos::ingles() {
                                    format!("Row {id}")
                                } else {
                                    format!("Fila {id}")
                                },
                            );
                        }
                    })
                    .response
                    .widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::ComboBox,
                            true,
                            crate::textos::tr("Seleccionar fila"),
                        )
                    });
                if ui
                    .add_enabled(
                        puntos.iter().any(|r| Some(r.0) == self.fila),
                        egui::Button::new(crate::textos::tr("Ver en tabla")),
                    )
                    .clicked()
                {
                    self.abierto = false;
                }
            });
        });
        if modal.should_close() {
            self.abierto = false;
        }
        if !self.abierto {
            self.centrar = self.fila.is_some();
        }
    }
}
