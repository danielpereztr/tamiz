//! Iconos vectoriales. La fuente por defecto de egui no incluye símbolos,
//! así que se dibujan con trazos: nítidos a cualquier escala y sin
//! depender de fuentes del sistema. Un icono nunca es la única señal:
//! siempre lo acompaña un texto visible o un nombre accesible.

use eframe::egui::{
    self, Color32, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icono {
    Abrir,
    Deshacer,
    Rehacer,
    Guardar,
    Mas,
    Borrar,
    Duplicar,
    Encuadrar,
    Lista,
    Lienzo,
    Cancelar,
    Reintentar,
    Visto,
    Cruz,
    Aviso,
    Reloj,
    Pausa,
    Giro,
    Flecha,
    Tabla,
    Formula,
    Embudo,
    Media,
    Info,
    Teclado,
    Enchufe,
    /// Círculo con interrogación: «¿Qué hace?».
    Ayuda,
    /// Chincheta: fijar el panel de ayuda.
    Fijar,
    /// Tres puntos: menú «Más».
    Menu,
    /// Valores ordenados con el central destacado.
    Mediana,
    /// Diagrama de caja: cuartiles y percentiles.
    Caja,
    /// Flechas opuestas: dispersión y rangos.
    Dispersion,
    /// Marcas de recuento.
    Contar,
    /// Barras: resumen genérico (suma, mínimo, máximo).
    Resumen,
    /// Panel lateral con lista: biblioteca de operaciones.
    Biblioteca,
}

/// Dibuja `icono` centrado en `rect`.
pub fn pintar(painter: &egui::Painter, rect: Rect, icono: Icono, color: Color32) {
    let s = rect.width().min(rect.height());
    let c = rect.center();
    let w = (s * 0.11).max(1.2);
    let st = Stroke::new(w, color);
    let p = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let linea = |a: Pos2, b: Pos2| painter.line_segment([a, b], st);
    let poli = |pts: Vec<Pos2>| painter.add(Shape::line(pts, st));
    match icono {
        Icono::Abrir => {
            poli(vec![
                p(-0.38, 0.3),
                p(-0.38, -0.28),
                p(-0.12, -0.28),
                p(-0.04, -0.18),
                p(0.34, -0.18),
                p(0.34, 0.3),
                p(-0.38, 0.3),
            ]);
            linea(p(-0.38, -0.05), p(0.34, -0.05));
        }
        Icono::Deshacer | Icono::Rehacer => {
            let signo = if icono == Icono::Deshacer { 1.0 } else { -1.0 };
            let arco: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let t = std::f32::consts::PI * (i as f32 / 14.0);
                    p(signo * 0.28 * t.cos(), 0.12 - 0.3 * t.sin())
                })
                .collect();
            let fin = *arco.last().unwrap();
            poli(arco);
            linea(fin, fin + vec2(-0.13 * s, -0.12 * s));
            linea(fin, fin + vec2(0.13 * s, -0.12 * s));
        }
        Icono::Guardar => {
            painter.rect_stroke(
                Rect::from_center_size(c, Vec2::splat(s * 0.7)),
                s * 0.06,
                st,
                StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(-0.18, -0.35), p(0.18, -0.1)),
                0.0,
                st,
                StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(-0.22, 0.08), p(0.22, 0.35)),
                0.0,
                st,
                StrokeKind::Middle,
            );
        }
        Icono::Mas => {
            linea(p(-0.32, 0.0), p(0.32, 0.0));
            linea(p(0.0, -0.32), p(0.0, 0.32));
        }
        Icono::Borrar => {
            linea(p(-0.34, -0.24), p(0.34, -0.24));
            linea(p(-0.1, -0.34), p(0.1, -0.34));
            poli(vec![
                p(-0.25, -0.24),
                p(-0.2, 0.36),
                p(0.2, 0.36),
                p(0.25, -0.24),
            ]);
            linea(p(-0.06, -0.08), p(-0.06, 0.22));
            linea(p(0.07, -0.08), p(0.07, 0.22));
        }
        Icono::Duplicar => {
            painter.rect_stroke(
                Rect::from_min_max(p(-0.34, -0.34), p(0.12, 0.12)),
                s * 0.05,
                st,
                StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(-0.12, -0.12), p(0.34, 0.34)),
                s * 0.05,
                st,
                StrokeKind::Middle,
            );
        }
        Icono::Encuadrar => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let esq = p(0.34 * x, 0.34 * y);
                linea(esq, esq + vec2(-x * 0.18 * s, 0.0));
                linea(esq, esq + vec2(0.0, -y * 0.18 * s));
            }
            painter.circle_filled(c, s * 0.07, color);
        }
        Icono::Lista => {
            for y in [-0.25, 0.0, 0.25] {
                painter.circle_filled(p(-0.3, y), s * 0.05, color);
                linea(p(-0.15, y), p(0.35, y));
            }
        }
        Icono::Lienzo => {
            painter.rect_stroke(
                Rect::from_center_size(p(-0.22, -0.18), Vec2::splat(s * 0.26)),
                s * 0.04,
                st,
                StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_center_size(p(0.22, 0.2), Vec2::splat(s * 0.26)),
                s * 0.04,
                st,
                StrokeKind::Middle,
            );
            poli(vec![
                p(-0.09, -0.18),
                p(0.0, -0.18),
                p(0.0, 0.2),
                p(0.09, 0.2),
            ]);
        }
        Icono::Cancelar => {
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::splat(s * 0.5)),
                s * 0.06,
                color,
            );
        }
        Icono::Reintentar | Icono::Giro => {
            let arco: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let t = 0.4 + 5.0 * (i as f32 / 20.0);
                    p(0.3 * t.cos(), 0.3 * t.sin())
                })
                .collect();
            let fin = *arco.last().unwrap();
            poli(arco);
            linea(fin, fin + vec2(0.17 * s, -0.02 * s));
            linea(fin, fin + vec2(0.04 * s, 0.17 * s));
        }
        Icono::Visto => {
            poli(vec![p(-0.32, 0.02), p(-0.1, 0.24), p(0.34, -0.24)]);
        }
        Icono::Cruz => {
            linea(p(-0.26, -0.26), p(0.26, 0.26));
            linea(p(0.26, -0.26), p(-0.26, 0.26));
        }
        Icono::Aviso => {
            poli(vec![
                p(0.0, -0.36),
                p(0.38, 0.32),
                p(-0.38, 0.32),
                p(0.0, -0.36),
            ]);
            linea(p(0.0, -0.1), p(0.0, 0.1));
            painter.circle_filled(p(0.0, 0.2), w * 0.75, color);
        }
        Icono::Reloj => {
            painter.circle_stroke(c, s * 0.34, st);
            linea(c, p(0.0, -0.2));
            linea(c, p(0.15, 0.08));
        }
        Icono::Pausa => {
            painter.circle_stroke(c, s * 0.34, st);
            linea(p(-0.09, -0.14), p(-0.09, 0.14));
            linea(p(0.09, -0.14), p(0.09, 0.14));
        }
        Icono::Flecha => {
            linea(p(-0.32, 0.0), p(0.3, 0.0));
            linea(p(0.3, 0.0), p(0.1, -0.18));
            linea(p(0.3, 0.0), p(0.1, 0.18));
        }
        Icono::Tabla => {
            painter.rect_stroke(
                Rect::from_center_size(c, vec2(s * 0.72, s * 0.6)),
                s * 0.05,
                st,
                StrokeKind::Middle,
            );
            linea(p(-0.36, -0.1), p(0.36, -0.1));
            linea(p(-0.36, 0.1), p(0.36, 0.1));
            linea(p(-0.08, -0.3), p(-0.08, 0.3));
        }
        Icono::Formula => {
            // «f(x)» estilizado: barra y paréntesis.
            poli(vec![
                p(-0.05, -0.35),
                p(-0.18, -0.35),
                p(-0.24, -0.25),
                p(-0.3, 0.35),
            ]);
            linea(p(-0.35, -0.08), p(-0.05, -0.08));
            poli(vec![p(0.08, -0.2), p(0.02, 0.05), p(0.08, 0.3)]);
            poli(vec![p(0.28, -0.2), p(0.34, 0.05), p(0.28, 0.3)]);
            linea(p(0.12, -0.05), p(0.24, 0.15));
            linea(p(0.24, -0.05), p(0.12, 0.15));
        }
        Icono::Embudo => {
            poli(vec![
                p(-0.36, -0.3),
                p(0.36, -0.3),
                p(0.08, 0.04),
                p(0.08, 0.34),
                p(-0.08, 0.26),
                p(-0.08, 0.04),
                p(-0.36, -0.3),
            ]);
        }
        Icono::Media => {
            // x̄: barra sobre una equis.
            linea(p(-0.24, -0.32), p(0.24, -0.32));
            linea(p(-0.22, -0.12), p(0.22, 0.32));
            linea(p(0.22, -0.12), p(-0.22, 0.32));
        }
        Icono::Info => {
            painter.circle_stroke(c, s * 0.36, st);
            linea(p(0.0, -0.04), p(0.0, 0.2));
            painter.circle_filled(p(0.0, -0.18), w * 0.75, color);
        }
        Icono::Teclado => {
            painter.rect_stroke(
                Rect::from_center_size(c, vec2(s * 0.8, s * 0.5)),
                s * 0.06,
                st,
                StrokeKind::Middle,
            );
            for x in [-0.22, 0.0, 0.22] {
                painter.circle_filled(p(x, -0.07), w * 0.6, color);
            }
            linea(p(-0.18, 0.1), p(0.18, 0.1));
        }
        Icono::Enchufe => {
            linea(p(-0.1, -0.35), p(-0.1, -0.15));
            linea(p(0.1, -0.35), p(0.1, -0.15));
            poli(vec![
                p(-0.24, -0.15),
                p(0.24, -0.15),
                p(0.24, 0.02),
                p(0.0, 0.2),
                p(-0.24, 0.02),
                p(-0.24, -0.15),
            ]);
            linea(p(0.0, 0.2), p(0.0, 0.36));
        }
        Icono::Ayuda => {
            painter.circle_stroke(c, s * 0.36, st);
            poli(vec![
                p(-0.11, -0.1),
                p(-0.08, -0.19),
                p(0.0, -0.22),
                p(0.09, -0.19),
                p(0.12, -0.1),
                p(0.06, -0.02),
                p(0.0, 0.03),
                p(0.0, 0.09),
            ]);
            painter.circle_filled(p(0.0, 0.2), w * 0.75, color);
        }
        Icono::Fijar => {
            poli(vec![
                p(-0.14, -0.34),
                p(0.14, -0.34),
                p(0.1, -0.06),
                p(0.22, 0.06),
                p(-0.22, 0.06),
                p(-0.1, -0.06),
                p(-0.14, -0.34),
            ]);
            linea(p(0.0, 0.06), p(0.0, 0.36));
        }
        Icono::Menu => {
            for x in [-0.24, 0.0, 0.24] {
                painter.circle_filled(p(x, 0.0), w * 1.1, color);
            }
        }
        Icono::Mediana => {
            for (i, alto) in [0.2, 0.34, 0.46, 0.56, 0.66].iter().enumerate() {
                let x = -0.3 + i as f32 * 0.15;
                let st_barra = if i == 2 {
                    Stroke::new(w * 1.9, color)
                } else {
                    st
                };
                painter.line_segment([p(x, 0.34), p(x, 0.34 - alto)], st_barra);
            }
        }
        Icono::Caja => {
            linea(p(-0.36, 0.0), p(-0.2, 0.0));
            linea(p(0.2, 0.0), p(0.36, 0.0));
            painter.rect_stroke(
                Rect::from_min_max(p(-0.2, -0.18), p(0.2, 0.18)),
                s * 0.03,
                st,
                StrokeKind::Middle,
            );
            linea(p(0.02, -0.18), p(0.02, 0.18));
            linea(p(-0.36, -0.1), p(-0.36, 0.1));
            linea(p(0.36, -0.1), p(0.36, 0.1));
        }
        Icono::Dispersion => {
            linea(p(-0.34, 0.0), p(0.34, 0.0));
            poli(vec![p(-0.2, -0.13), p(-0.34, 0.0), p(-0.2, 0.13)]);
            poli(vec![p(0.2, -0.13), p(0.34, 0.0), p(0.2, 0.13)]);
            painter.circle_filled(p(0.0, -0.2), w * 0.9, color);
            painter.circle_filled(p(0.1, 0.2), w * 0.9, color);
            painter.circle_filled(p(-0.12, 0.2), w * 0.9, color);
        }
        Icono::Contar => {
            for x in [-0.24, -0.1, 0.04, 0.18] {
                linea(p(x, -0.26), p(x, 0.26));
            }
            linea(p(-0.32, 0.2), p(0.3, -0.2));
        }
        Icono::Resumen => {
            for (i, alto) in [0.36, 0.56, 0.26].iter().enumerate() {
                let x = -0.22 + i as f32 * 0.22;
                painter.rect_stroke(
                    Rect::from_min_max(p(x - 0.07, 0.32 - alto), p(x + 0.07, 0.32)),
                    0.0,
                    st,
                    StrokeKind::Middle,
                );
            }
        }
        Icono::Biblioteca => {
            painter.rect_stroke(
                Rect::from_center_size(c, vec2(s * 0.72, s * 0.66)),
                s * 0.06,
                st,
                StrokeKind::Middle,
            );
            linea(p(-0.14, -0.33), p(-0.14, 0.33));
            for y in [-0.14, 0.02, 0.18] {
                linea(p(-0.02, y), p(0.24, y));
            }
        }
    }
}

/// Espacio para un icono en línea con el texto.
pub fn en_linea(ui: &mut Ui, icono: Icono, color: Color32) {
    let lado = ui.text_style_height(&egui::TextStyle::Body);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(lado), Sense::hover());
    pintar(ui.painter(), rect.shrink(1.0), icono, color);
}

/// Botón con icono y texto visible.
pub fn boton(ui: &mut Ui, icono: Icono, texto: &str) -> Response {
    boton_con(ui, icono, texto, true, false)
}

/// Botón con icono y texto, con estado activo/seleccionado.
pub fn boton_con(
    ui: &mut Ui,
    icono: Icono,
    texto: &str,
    habilitado: bool,
    seleccionado: bool,
) -> Response {
    let alto = ui.spacing().interact_size.y.max(26.0);
    let galeria = ui.painter().layout_no_wrap(
        texto.to_owned(),
        egui::TextStyle::Button.resolve(ui.style()),
        Color32::PLACEHOLDER,
    );
    let ancho_texto = if texto.is_empty() {
        0.0
    } else {
        galeria.size().x + 6.0
    };
    let lado_icono = alto * 0.62;
    let relleno = ui.spacing().button_padding.x;
    let tam = vec2(relleno * 2.0 + lado_icono + ancho_texto, alto);
    let sentido = if habilitado {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, respuesta) = ui.allocate_exact_size(tam, sentido);
    respuesta.widget_info(|| WidgetInfo::selected(Role::Button, habilitado, seleccionado, texto));
    if ui.is_rect_visible(rect) {
        let visuales = if habilitado {
            ui.style().interact_selectable(&respuesta, seleccionado)
        } else {
            ui.visuals().widgets.noninteractive
        };
        let fondo = if seleccionado {
            ui.visuals().selection.bg_fill
        } else if respuesta.hovered() || respuesta.has_focus() {
            visuales.bg_fill
        } else {
            visuales.weak_bg_fill
        };
        ui.painter().rect(
            rect,
            visuales.corner_radius,
            fondo,
            visuales.bg_stroke,
            StrokeKind::Inside,
        );
        let color = if habilitado {
            visuales.fg_stroke.color
        } else {
            ui.visuals().weak_text_color()
        };
        let icono_rect = Rect::from_min_size(
            pos2(rect.left() + relleno, rect.center().y - lado_icono / 2.0),
            Vec2::splat(lado_icono),
        );
        pintar(ui.painter(), icono_rect, icono, color);
        if !texto.is_empty() {
            ui.painter().galley(
                pos2(
                    icono_rect.right() + 6.0,
                    rect.center().y - galeria.size().y / 2.0,
                ),
                galeria,
                color,
            );
        }
    }
    if habilitado {
        respuesta
    } else {
        respuesta.on_hover_cursor(egui::CursorIcon::NotAllowed)
    }
}

/// Botón principal: fondo de acento y texto blanco. Solo uno por zona.
pub fn boton_primario(ui: &mut Ui, icono: Icono, texto: &str, habilitado: bool) -> Response {
    let alto = ui.spacing().interact_size.y.max(30.0);
    let fuente = egui::FontId::proportional(14.5);
    let galeria = ui
        .painter()
        .layout_no_wrap(texto.to_owned(), fuente, crate::tema::panel());
    let lado_icono = alto * 0.55;
    let tam = vec2(14.0 * 2.0 + lado_icono + 8.0 + galeria.size().x, alto);
    let (rect, respuesta) = ui.allocate_exact_size(
        tam,
        if habilitado {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    respuesta.widget_info(|| WidgetInfo::labeled(Role::Button, habilitado, texto));
    if ui.is_rect_visible(rect) {
        let fondo = if !habilitado {
            crate::tema::deshabilitado()
        } else if respuesta.is_pointer_button_down_on() {
            crate::tema::acento_oscuro()
        } else if respuesta.hovered() {
            crate::tema::acento_hover()
        } else {
            crate::tema::acento()
        };
        ui.painter().rect_filled(rect, 7.0, fondo);
        if respuesta.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(2.5),
                9.0,
                Stroke::new(2.0, crate::tema::foco()),
                StrokeKind::Outside,
            );
        }
        let icono_rect = Rect::from_min_size(
            pos2(rect.left() + 14.0, rect.center().y - lado_icono / 2.0),
            Vec2::splat(lado_icono),
        );
        pintar(ui.painter(), icono_rect, icono, crate::tema::panel());
        ui.painter().galley(
            pos2(
                icono_rect.right() + 8.0,
                rect.center().y - galeria.size().y / 2.0,
            ),
            galeria,
            crate::tema::panel(),
        );
    }
    respuesta
}

/// Botón solo con icono: el nombre accesible y la ayuda son obligatorios.
pub fn boton_icono(ui: &mut Ui, icono: Icono, nombre: &str) -> Response {
    let alto = ui.spacing().interact_size.y.max(24.0);
    let (rect, respuesta) = ui.allocate_exact_size(Vec2::splat(alto), Sense::click());
    respuesta.widget_info(|| WidgetInfo::labeled(Role::Button, true, nombre));
    if ui.is_rect_visible(rect) {
        let v = ui.style().interact(&respuesta);
        if respuesta.hovered() || respuesta.has_focus() {
            ui.painter().rect(
                rect,
                v.corner_radius,
                v.bg_fill,
                v.bg_stroke,
                StrokeKind::Inside,
            );
        }
        pintar(
            ui.painter(),
            rect.shrink(alto * 0.22),
            icono,
            v.fg_stroke.color,
        );
    }
    respuesta.on_hover_text(nombre)
}

/// Botón solo con icono que además puede estar seleccionado (pestañas).
pub fn boton_icono_sel(ui: &mut Ui, icono: Icono, nombre: &str, seleccionado: bool) -> Response {
    let alto = ui.spacing().interact_size.y.max(26.0);
    let (rect, respuesta) = ui.allocate_exact_size(vec2(alto + 6.0, alto), Sense::click());
    respuesta.widget_info(|| WidgetInfo::selected(Role::Button, true, seleccionado, nombre));
    if ui.is_rect_visible(rect) {
        let v = ui.style().interact_selectable(&respuesta, seleccionado);
        let fondo = if seleccionado {
            ui.visuals().selection.bg_fill
        } else if respuesta.hovered() || respuesta.has_focus() {
            v.bg_fill
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect(
            rect,
            v.corner_radius,
            fondo,
            v.bg_stroke,
            StrokeKind::Inside,
        );
        pintar(
            ui.painter(),
            rect.shrink(alto * 0.22),
            icono,
            v.fg_stroke.color,
        );
    }
    respuesta.on_hover_text(nombre)
}
