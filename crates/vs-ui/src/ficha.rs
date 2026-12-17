//! Ficha «¿Qué hace esta operación?».
//!
//! Se abre desde la biblioteca, la paleta o el inspector (clic o F1 sobre la
//! operación enfocada), se cierra con Esc devolviendo el foco y se puede
//! fijar para seguir editando con ella a la vista. Abrirla o cerrarla nunca
//! modifica el análisis.
//!
//! Sin datos muestra un ejemplo escrito a mano y rotulado como tal. Con un
//! paso de esa operación seleccionado añade «Con tus datos»: método,
//! sustitución y recuentos tal como los devolvió el motor. Si la revisión
//! cambia, esa parte se retira hasta que llega el resultado nuevo.

use crate::app::{App, Destino};
use crate::catalogo;
use crate::documento::{Condicion, Operacion, PasoId};
use crate::formato::{self, Formato};
use crate::iconos::{self, Icono};
use crate::sesion::EstadoPaso;
use crate::tema;
use crate::textos::{t, tf};
use eframe::egui::{self, Id, RichText, Sense, Ui};
use vs_contract as c;

/// Ficha abierta.
#[derive(Debug, Clone, PartialEq)]
pub struct Ficha {
    pub id: &'static str,
    /// Paso del ejemplo interactivo (desde 0).
    pub paso: usize,
    pub fijada: bool,
    /// Control que tenía el foco al abrirla, para devolvérselo al cerrar.
    pub volver_foco: Option<Id>,
    /// Pedir foco al título en el próximo fotograma.
    pub enfocar: bool,
}

/// Paso del documento cuyos resultados ilustran la ficha `id`.
pub fn paso_contexto(app: &App, id: &str) -> Option<PasoId> {
    let sel = app.sel.as_deref()?;
    let paso = app.doc.paso(sel)?;
    (paso.op.id_catalogo() == id).then(|| sel.to_owned())
}

pub fn panel(app: &mut App, ui: &mut Ui, id: &'static str) {
    let Some(spec) = catalogo::spec(id) else {
        return;
    };
    let mut ficha = app.ficha.clone();
    let abierta_explicita = ficha.as_ref().is_some_and(|f| f.id == id);

    // Cabecera: icono, nombre, categoría y acciones de la ficha.
    ui.horizontal(|ui| {
        crate::biblioteca::icono_operacion(ui, spec, 34.0, true);
        ui.vertical(|ui| {
            ui.label(tema::seccion(&tf(
                "ficha.categoria",
                &[("categoria", t(catalogo::clave_categoria(spec.category)))],
            )));
            ui.label(tema::titulo(catalogo::nombre(id)));
        });
        if abierta_explicita {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if iconos::boton_icono(ui, Icono::Cruz, t("ficha.cerrar")).clicked() {
                    app.cerrar_ficha(ui.ctx());
                    ficha = None;
                }
                if let Some(f) = ficha.as_mut() {
                    let fijar = iconos::boton_con(
                        ui,
                        Icono::Fijar,
                        if f.fijada {
                            t("ficha.soltar")
                        } else {
                            t("ficha.fijar")
                        },
                        true,
                        f.fijada,
                    )
                    .on_hover_text(t("ficha.fijar.ayuda"));
                    if fijar.clicked() {
                        f.fijada = !f.fijada;
                        // Fijada, se ve bajo los parámetros mientras se edita.
                        if f.fijada {
                            app.pestana = crate::inspector::Pestana::Parametros;
                        }
                        app.ficha = Some(f.clone());
                    }
                }
            });
        }
    });
    ui.add_space(6.0);

    // La pregunta que responde: el gancho educativo.
    let pregunta = ui.add(
        egui::Label::new(
            RichText::new(catalogo::campo(id, "pregunta"))
                .size(18.0)
                .color(tema::acento_oscuro()),
        )
        .wrap()
        .sense(Sense::focusable_noninteractive()),
    );
    pregunta.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Heading, true, catalogo::campo(id, "pregunta"))
    });
    if let Some(f) = ficha.as_mut()
        && f.id == id
        && f.enfocar
    {
        pregunta.request_focus();
        f.enfocar = false;
        app.ficha = Some(f.clone());
    }
    ui.add_space(2.0);
    ui.label(RichText::new(catalogo::campo(id, "significado")).color(tema::texto()));
    ui.add_space(8.0);

    // Con tus datos (si hay un paso de esta operación seleccionado).
    if let Some(paso) = paso_contexto(app, id) {
        con_tus_datos(app, ui, &paso);
        ui.add_space(8.0);
    }

    let test = paso_contexto(app, id).and_then(|paso| match &app.doc.paso(&paso)?.op {
        Operacion::Contraste(q) => Some(q.kind),
        _ => None,
    });
    // Ejemplo interactivo escrito a mano.
    if test.is_none_or(|k| k == c::TestKind::OneT) {
        ejemplo(app, ui, id);
    }
    ui.add_space(8.0);

    // Ficha técnica breve.
    egui::Grid::new(("ficha_datos", id))
        .num_columns(2)
        .spacing([10.0, 6.0])
        .min_col_width(78.0)
        .show(ui, |ui| {
            for (clave, campo) in [
                ("ficha.entrada", "entrada"),
                ("ficha.salida", "salida"),
                ("ficha.ausentes", "ausentes"),
                ("ficha.limite", "limite"),
            ] {
                ui.label(tema::seccion(t(clave)));
                ui.add(egui::Label::new(catalogo::campo(id, campo)).wrap());
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("ficha.formula"))
        .id_salt(("ficha_formula", id))
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(tema::panel_hundido())
                .stroke(egui::Stroke::new(1.0, tema::borde()))
                .corner_radius(6)
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let formula = if let Some(k) = test {
                        RichText::new(crate::contrastes::formula(k)).color(tema::acento_oscuro())
                    } else {
                        tema::expresion(catalogo::campo(id, "formula"))
                    };
                    ui.add(egui::Label::new(formula).wrap());
                });
            ui.add_space(4.0);
            ui.label(tema::seccion(t("ficha.supuestos")));
            if let Some(k) = test {
                ui.label(crate::contrastes::help(k));
            }
            ui.add(egui::Label::new(catalogo::campo(id, "supuestos")).wrap());
        });

    // Añadir desde la ficha (acción distinta y explícita).
    if abierta_explicita && paso_contexto(app, id).is_none() {
        let destino = destino_actual(app);
        let motivo = crate::biblioteca::impedimento(app, spec, destino.as_ref());
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            let b = iconos::boton_primario(
                ui,
                Icono::Mas,
                &tf("biblioteca.anadir", &[("op", catalogo::nombre(id))]),
                motivo.is_none() && destino.is_some(),
            );
            if b.clicked()
                && let Some(d) = destino.clone()
            {
                app.paleta = None;
                app.cerrar_ficha(ui.ctx());
                app.crear_paso(&d, id);
            }
            if let Some(m) = motivo {
                ui.label(tema::meta(m));
            }
        });
    }
}

fn ejemplo(app: &mut App, ui: &mut Ui, id: &'static str) {
    let pasos = catalogo::pasos_ejemplo(id);
    if pasos.is_empty() {
        return;
    }
    let mut indice = app
        .ficha
        .as_ref()
        .filter(|f| f.id == id)
        .map_or(app.paso_ejemplo, |f| f.paso)
        .min(pasos.len() - 1);
    egui::Frame::new()
        .fill(tema::panel_hundido())
        .stroke(egui::Stroke::new(1.0, tema::borde()))
        .corner_radius(8)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(tema::seccion(t("ficha.ejemplo")));
                ui.label(tema::meta(t("ficha.ejemplo.aviso")));
            });
            ui.add_space(4.0);
            let paso = &pasos[indice];
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (i, v) in paso.valores.iter().enumerate() {
                    ficha_valor(ui, v, paso.resaltados.contains(&i));
                }
            });
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(paso.texto).color(tema::texto())).wrap());
            if pasos.len() > 1 {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(indice > 0, egui::Button::new(t("ficha.ejemplo.anterior")))
                        .clicked()
                    {
                        indice -= 1;
                    }
                    ui.label(tema::meta(tf(
                        "ficha.ejemplo.paso",
                        &[
                            ("n", &(indice + 1).to_string()),
                            ("total", &pasos.len().to_string()),
                        ],
                    )));
                    if ui
                        .add_enabled(
                            indice + 1 < pasos.len(),
                            egui::Button::new(t("ficha.ejemplo.siguiente")),
                        )
                        .clicked()
                    {
                        indice += 1;
                    }
                });
            }
        });
    match app.ficha.as_mut().filter(|f| f.id == id) {
        Some(f) => f.paso = indice,
        None => app.paso_ejemplo = indice,
    }
}

/// Valor del ejemplo como ficha pequeña; resaltado con fondo y borde.
fn ficha_valor(ui: &mut Ui, texto: &str, resaltado: bool) {
    let ausente = texto == "—";
    let galeria = ui.painter().layout_no_wrap(
        if ausente {
            t("valor.ausente").to_owned()
        } else {
            texto.to_owned()
        },
        tema::fuente(tema::EXPRESION),
        tema::texto(),
    );
    let tam = galeria.size() + egui::vec2(16.0, 8.0);
    let (r, resp) = ui.allocate_exact_size(egui::vec2(tam.x.max(30.0), tam.y), Sense::hover());
    let (fondo, borde) = if resaltado {
        (tema::resalte(), egui::Stroke::new(1.5, tema::aviso()))
    } else {
        (tema::panel(), egui::Stroke::new(1.0, tema::borde()))
    };
    ui.painter()
        .rect(r, 6.0, fondo, borde, egui::StrokeKind::Inside);
    ui.painter().galley(
        r.center() - galeria.size() / 2.0,
        galeria,
        if ausente {
            tema::aviso()
        } else {
            tema::texto()
        },
    );
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Label,
            true,
            if resaltado {
                tf("ficha.valor.resaltado", &[("v", texto)])
            } else {
                texto.to_owned()
            },
        )
    });
}

/// Método, sustitución y recuentos del motor para el paso seleccionado.
fn con_tus_datos(app: &mut App, ui: &mut Ui, id: &str) {
    let estado = app.estado(id);
    let Some(paso) = app.doc.paso(id).cloned() else {
        return;
    };
    let f = app.formato;
    egui::Frame::new()
        .fill(tema::acento_suave())
        .stroke(egui::Stroke::new(1.0, tema::acento_medio()))
        .corner_radius(8)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(tema::seccion(t("ficha.datos")));
                ui.label(tema::meta(catalogo::expresion(&paso.op, &f)));
            });
            ui.add_space(4.0);
            match &estado {
                EstadoPaso::Vigente(step) => sustitucion(app, ui, &paso.op, id, step),
                EstadoPaso::Ejecutando { .. } | EstadoPaso::Obsoleto(_) | EstadoPaso::Pendiente => {
                    ui.horizontal_wrapped(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(t("ficha.datos.retirada")).color(tema::texto_suave()),
                        );
                    });
                }
                EstadoPaso::Error(fallo) => {
                    let m = crate::errores::traducir(&fallo.error, &app.doc);
                    ui.label(RichText::new(m.titulo).color(tema::error()));
                    ui.label(m.detalle);
                }
                otro => {
                    ui.label(RichText::new(t(otro.clave())).color(tema::texto_suave()));
                }
            }
        });
}

fn linea(ui: &mut Ui, etiqueta: &str, valor: impl Into<String>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(tema::meta(etiqueta));
        ui.label(tema::expresion(valor));
    });
}

fn sustitucion(app: &App, ui: &mut Ui, op: &Operacion, id: &str, step: &c::Step) {
    let f = app.formato;
    match (op, step) {
        (Operacion::Contraste(q), c::Step::Test { report: r, .. }) => {
            ui.strong(crate::contrastes::nombre(q.kind));
            ui.label(format!(
                "{} = {} · {} · α = {}",
                r.symbol,
                f.numero(r.statistic),
                crate::contrastes::p(r.p),
                f.numero(q.alpha)
            ));
            recuentos(ui, &f, r.n, r.missing);
        }
        (
            Operacion::Resumir { columna, .. },
            c::Step::Mean {
                n,
                missing,
                sum,
                value,
                ..
            },
        ) => {
            let (valores, completos) = valores_entrada(app, id, columna);
            linea(ui, t("ficha.metodo"), t("ficha.metodo.media"));
            ui.add(
                egui::Label::new(
                    tema::expresion(formato::explicar_media(
                        &f, &valores, completos, *sum, *n, *value,
                    ))
                    .size(15.0),
                )
                .wrap(),
            );
            recuentos(ui, &f, *n, *missing);
        }
        (
            Operacion::Resumir { columna, .. },
            c::Step::Summary {
                n,
                missing,
                output,
                explanation,
                ..
            },
        ) => {
            explicar_resumen(ui, &f, columna, output, explanation, *n);
            recuentos(ui, &f, *n, *missing);
        }
        (
            Operacion::Filtrar { columna, condicion },
            c::Step::Filter {
                rows,
                excluded_false,
                excluded_missing,
                ..
            },
        ) => {
            let total = rows + excluded_false + excluded_missing;
            linea(
                ui,
                t("ficha.condicion"),
                catalogo::texto_condicion(columna, *condicion, &f),
            );
            ui.label(tf(
                "ficha.filtro.quedan",
                &[
                    ("n", &f.numero(*rows as f64)),
                    ("total", &f.numero(total as f64)),
                ],
            ));
            if !matches!(condicion, Condicion::Presente | Condicion::Ausente) {
                ui.label(tf(
                    "ficha.filtro.valor",
                    &[
                        ("n", &f.numero(*excluded_false as f64)),
                        (
                            "condicion",
                            &catalogo::texto_no_cumple(columna, *condicion, &f),
                        ),
                    ],
                ));
            }
            ui.label(tf(
                "ficha.filtro.ausencia",
                &[("n", &f.numero(*excluded_missing as f64))],
            ));
        }
        (
            Operacion::Calcular { .. },
            c::Step::Derive {
                rows,
                missing_output,
                ..
            },
        ) => {
            ui.label(tf(
                "ficha.calcular.filas",
                &[("n", &f.numero(*rows as f64))],
            ));
            if *missing_output > 0 {
                ui.label(tf(
                    "ficha.calcular.ausentes",
                    &[("n", &f.numero(*missing_output as f64))],
                ));
            }
            ui.label(tema::meta(t("ficha.calcular.tabla")));
        }
        (_, c::Step::Model { report, .. }) => crate::inspector::modelo(ui, report, &f),
        (Operacion::Fuente, c::Step::Source { rows, .. }) => {
            ui.label(tf("dato.filas", &[("n", &f.numero(*rows as f64))]));
        }
        _ => {
            ui.label(tema::meta(t("ficha.datos.sin_detalle")));
        }
    }
}

fn recuentos(ui: &mut Ui, f: &Formato, n: u64, missing: u64) {
    ui.label(tf(
        "inspector.resultado.n",
        &[
            ("n", &f.numero(n as f64)),
            ("ausentes", &f.numero(missing as f64)),
        ],
    ));
}

/// Valores válidos visibles de la entrada (página vigente) para desplegar
/// una suma. No se calcula con ellos: se enumeran.
fn valores_entrada(app: &App, id: &str, columna: &str) -> (Vec<f64>, bool) {
    let Some(entrada) = app.doc.paso(id).and_then(|p| p.entrada.clone()) else {
        return (Vec::new(), false);
    };
    let Some((vista, vigente)) = app.sesion.vista_de(&app.doc, &entrada) else {
        return (Vec::new(), false);
    };
    if !vigente {
        return (Vec::new(), false);
    }
    let Some(idx) = vista.pagina.columns.iter().position(|c| c == columna) else {
        return (Vec::new(), false);
    };
    let valores = vista
        .pagina
        .rows
        .iter()
        .filter_map(|r| r.cells.get(idx).copied().flatten())
        .collect();
    let completos = vista.offset == 0 && vista.pagina.rows.len() as u64 == vista.pagina.total;
    (valores, completos)
}

/// Explicación estructurada que devuelve el motor para un resumen.
fn explicar_resumen(
    ui: &mut Ui,
    f: &Formato,
    columna: &str,
    output: &c::SummaryOutput,
    explanation: &c::Explanation,
    n: u64,
) {
    let valores: Vec<f64> = match output {
        c::SummaryOutput::Scalar { value } => vec![*value],
        c::SummaryOutput::Quartiles { q1, median, q3 } => vec![*q1, *median, *q3],
        c::SummaryOutput::Count { .. } => Vec::new(),
    };
    match explanation {
        c::Explanation::Type7 { points } => {
            linea(ui, t("ficha.metodo"), t("ficha.metodo.type7"));
            ui.label(tf(
                "ficha.orden.n",
                &[("n", &f.numero(n as f64)), ("columna", columna)],
            ));
            for (i, p) in points.iter().enumerate() {
                let posicion = if p.lower_position == p.upper_position {
                    tf(
                        "ficha.orden.posicion",
                        &[("p", &p.lower_position.to_string())],
                    )
                } else {
                    tf(
                        "ficha.orden.entre",
                        &[
                            ("a", &p.lower_position.to_string()),
                            ("b", &p.upper_position.to_string()),
                        ],
                    )
                };
                // Con un único valor de salida, el último punto lo produce.
                let valor = if valores.len() == points.len() {
                    valores.get(i).copied()
                } else if points.len() == 1 {
                    valores.first().copied()
                } else {
                    None
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(tema::meta(posicion));
                    ui.label(tema::expresion(formato::explicar_orden(f, p, valor)).size(15.0));
                });
            }
        }
        c::Explanation::Extremes { min, max } => {
            linea(ui, t("ficha.metodo"), t("ficha.metodo.extremos"));
            linea(
                ui,
                t("ficha.extremos"),
                tf(
                    "ficha.extremos.valor",
                    &[("min", &f.numero(*min)), ("max", &f.numero(*max))],
                ),
            );
        }
        c::Explanation::Moments { mean, denominator } => {
            linea(ui, t("ficha.metodo"), t("ficha.metodo.momentos"));
            linea(ui, t("ficha.momentos.media"), f.numero(*mean));
            linea(
                ui,
                t("ficha.momentos.denominador"),
                f.numero(*denominator as f64),
            );
        }
        c::Explanation::CompensatedSum => {
            linea(ui, t("ficha.metodo"), t("ficha.metodo.suma"));
        }
        c::Explanation::Count => {
            linea(ui, t("ficha.metodo"), t("ficha.metodo.recuento"));
        }
    }
    let resultado = match output {
        c::SummaryOutput::Count { value } => f.numero(*value as f64),
        c::SummaryOutput::Scalar { value } => f.numero(*value),
        c::SummaryOutput::Quartiles { q1, median, q3 } => tf(
            "resultado.cuartiles",
            &[
                ("q1", &f.numero(*q1)),
                ("m", &f.numero(*median)),
                ("q3", &f.numero(*q3)),
            ],
        ),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(tema::meta(t("ficha.resultado")));
        ui.label(tema::cifra(resultado).size(22.0));
        ui.label(tema::meta(columna));
    });
}

/// Destino de «Añadir» cuando la ficha se abre desde la paleta.
pub fn destino_actual(app: &App) -> Option<Destino> {
    app.paleta
        .as_ref()
        .map(|p| p.destino.clone())
        .or_else(|| crate::biblioteca::destino_por_defecto(app))
}
