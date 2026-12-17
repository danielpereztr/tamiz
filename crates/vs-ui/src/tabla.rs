//! Vista previa paginada del paso seleccionado, con la columna nueva
//! resaltada y la explicación por fila compuesta con valores del motor.

use crate::app::App;
use crate::catalogo;
use crate::documento::{Operacion, Operando};
use crate::formato;
use crate::iconos::{self, Icono};
use crate::sesion::{EstadoPaso, FILAS_POR_PAGINA};
use crate::tema;
use crate::textos::{t, tf};
use eframe::egui::{self, Align, Layout, RichText, Sense, Ui, vec2};
use vs_contract as c;

/// Explicación por fila compuesta con celdas de la página.
type Explicador = Box<dyn Fn(&c::Row) -> String>;

const ANCHO_FILA: f32 = 64.0;
const ANCHO_COL: f32 = 110.0;
const ANCHO_EXPLICACION: f32 = 220.0;

pub fn panel(app: &mut App, ui: &mut Ui) {
    // Asa propia para cambiar la altura (el panel tiene tamaño exacto).
    let (asa, r) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::drag());
    let r = r.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    if r.dragged() {
        app.alto_vista = (app.alto_vista - r.drag_delta().y).clamp(140.0, 640.0);
    }
    if r.hovered() || r.dragged() {
        ui.painter().rect_filled(
            egui::Rect::from_center_size(asa.center(), vec2(48.0, 3.0)),
            2.0,
            tema::BORDE,
        );
    }
    contenido(app, ui);
}

fn contenido(app: &mut App, ui: &mut Ui) {
    if let Some(id) = app.sel.as_deref()
        && let Some(Operacion::Contraste(q)) = app.doc.paso(id).map(|p| &p.op)
        && let EstadoPaso::Vigente(c::Step::Test { report, .. }) = app.estado(id)
    {
        let en = crate::textos::ingles();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut app.ver_datos_del_nodo,
                false,
                if en { "Result" } else { "Resultado" },
            );
            ui.selectable_value(
                &mut app.ver_datos_del_nodo,
                true,
                if en { "Input data" } else { "Datos de entrada" },
            );
            ui.separator();
            ui.strong(crate::contrastes::nombre(q.kind));
            if !app.ver_datos_del_nodo
                && app
                    .borradores
                    .get(&format!("{id}:H0"))
                    .is_some_and(|draft| draft != &app.formato.editable(q.null))
            {
                let label = if en {
                    "Last result for"
                } else {
                    "Último resultado para"
                };
                ui.colored_label(
                    tema::ERROR,
                    format!("{label} H₀ = {}", app.formato.editable(q.null)),
                );
            }
        });
        if !app.ver_datos_del_nodo {
            crate::contrastes::grafico(ui, id, q, &report);
            return;
        }
    }

    let Some(objetivo) = app.objetivo_vista() else {
        ui.horizontal(|ui| {
            iconos::en_linea(ui, Icono::Tabla, tema::TEXTO_SUAVE);
            ui.label(RichText::new(t("vista.titulo")).strong());
        });
        ui.label(RichText::new(t("vista.vacia")).color(tema::TEXTO_SUAVE));
        return;
    };
    let paso = app.doc.paso(&objetivo).cloned().expect("objetivo existe");
    if paso.pendiente() {
        ui.label(crate::textos::tr("Conecta X e Y para ver la predicción."));
        return;
    }
    if matches!(&paso.op,Operacion::Tabla{modo:vs_contract::Shape::Assemble,columnas} if columnas.is_empty())
    {
        ui.heading(crate::textos::tr("Tabla vacía"));
        ui.label(crate::textos::tr(
            "Conecta las variables que quieras conservar o márcalas en Parámetros.",
        ));
        return;
    }
    if let Operacion::Calcular {
        operador: c::Arithmetic::Linear,
        operando: Operando::Modelo { objetivo: y, .. },
        ..
    } = &paso.op
        && let EstadoPaso::Vigente(c::Step::Model { report, .. }) = app.estado(&objetivo)
    {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut app.ver_datos_del_nodo,
                false,
                crate::textos::tr("Coeficientes"),
            );
            ui.selectable_value(
                &mut app.ver_datos_del_nodo,
                true,
                crate::textos::tr("Datos y predicciones"),
            );
            ui.separator();
            ui.strong(format!("Y · {}", paso.nombre(y)));
            if !app.ver_datos_del_nodo && report.fit.is_some() {
                crate::copiar::botones(app, ui, "tabla", |_| {
                    crate::copiar::Tabla::coeficientes(paso.nombre(y), &report)
                });
            }
        });
        if !app.ver_datos_del_nodo {
            egui::ScrollArea::both()
                .id_salt(("informe", &objetivo))
                .show(ui, |ui| {
                    crate::inspector::informe_lineal(ui, &objetivo, &report, &app.formato);
                });
            return;
        }
    }
    let nombre = catalogo::titulo_paso(&paso.op, &app.formato);
    let seleccion_es_media = app.sel.as_deref() != Some(objetivo.as_str());
    // Antes/Después: solo para pasos que transforman una tabla de entrada.
    let mut sel_paso = app.sel.as_deref().and_then(|s| app.doc.paso(s)).cloned();
    if !app.ver_antes
        && let Some(p) = &mut sel_paso
    {
        p.op = p.visible()
    }
    let puede_comparar = sel_paso
        .as_ref()
        .is_some_and(|p| p.entrada.is_some() && p.op.tipo().produce_tabla());
    let vista = app
        .sesion
        .vista_de(&app.doc, &objetivo)
        .map(|(v, vig)| (v.clone(), vig));
    let f = app.formato;

    // Cabecera: qué se muestra y cuántas filas.
    ui.horizontal_wrapped(|ui| {
        iconos::en_linea(ui, Icono::Tabla, tema::TEXTO_SUAVE);
        let titulo = if seleccion_es_media {
            let sel = sel_paso
                .as_ref()
                .map(|p| catalogo::titulo_paso(&p.op, &f))
                .unwrap_or_default();
            tf("vista.titulo.entrada", &[("paso", &sel)])
        } else {
            tf("vista.titulo.paso", &[("paso", &nombre)])
        };
        ui.label(tema::titulo(titulo).size(14.5));
        if puede_comparar {
            for (antes, clave) in [(true, "vista.antes"), (false, "vista.despues")] {
                if ui
                    .selectable_label(app.ver_antes == antes, t(clave))
                    .on_hover_text(t("vista.antes_despues.ayuda"))
                    .clicked()
                {
                    app.ver_antes = antes;
                    app.pagina = 0;
                }
            }
        }
        let paginada = vista
            .as_ref()
            .is_some_and(|(v, _)| v.pagina.total > FILAS_POR_PAGINA as u64);
        if !paginada && ui.available_width() > 220.0 {
            ui.add(
                egui::Label::new(
                    RichText::new(app.resumen(&objetivo))
                        .monospace()
                        .color(tema::TEXTO_SUAVE),
                )
                .truncate(),
            );
        }
        if let Some((v, vigente)) = &vista {
            ui.separator();
            ui.label(tf(
                "vista.total",
                &[("n", &f.numero(v.pagina.total as f64))],
            ));
            if let Some(texto) = descartes(app, &objetivo) {
                ui.label(RichText::new(texto).color(tema::TEXTO_SUAVE));
            }
            if !vigente {
                ui.separator();
                ui.spinner();
                ui.label(RichText::new(t("vista.actualizando")).color(tema::AVISO));
            }
        }
    });
    ui.add_space(4.0);

    let Some((vista, vigente)) = vista else {
        match app.estado(&objetivo) {
            EstadoPaso::Error(_) | EstadoPaso::Bloqueado { .. } => {
                ui.label(RichText::new(t("vista.sin_datos_error")).color(tema::ERROR));
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(t("vista.cargando")).color(tema::TEXTO_SUAVE));
                });
            }
        }
        return;
    };
    let pagina = &vista.pagina;
    if vigente && !pagina.rows.is_empty() {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    pagina.categories.len() < pagina.columns.len(),
                    egui::Button::new(crate::textos::tr("Gráfico")),
                )
                .on_hover_text(crate::textos::tr(
                    "Ver y seleccionar las observaciones de esta página",
                ))
                .clicked()
            {
                app.grafico
                    .abrir(pagina, sel_paso.as_ref().and_then(|p| p.op.columna()));
            }
            crate::copiar::botones(app, ui, "página", |app| {
                crate::copiar::Tabla::pagina(pagina, &nombre, app.pagina)
            });
        });
        let filtro = match sel_paso.as_ref().filter(|p| p.y.is_empty()).map(|p| &p.op) {
            Some(Operacion::Filtrar { columna, condicion }) => Some((columna.as_str(), *condicion)),
            _ => None,
        };
        app.grafico.mostrar(ui.ctx(), pagina, &f, filtro);
    }
    if pagina.total > FILAS_POR_PAGINA as u64 {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                paginacion(app, ui, pagina.total)
            });
        });
    }
    if pagina.rows.is_empty() {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            iconos::en_linea(ui, Icono::Aviso, tema::AVISO);
            ui.label(
                RichText::new(if pagina.total == 0 {
                    t("vista.sin_filas")
                } else {
                    t("vista.fuera_rango")
                })
                .color(tema::AVISO),
            );
        });
        return;
    }

    // Columnas que usa el paso seleccionado (fondo azul suave) y la que crea
    // (resaltada en amarillo). Sin selección útil, la elegida en «Datos».
    let (mut usadas, creada): (Vec<String>, Option<String>) = match sel_paso.as_ref().map(|p| &p.op)
    {
        Some(op @ Operacion::Calcular { nombre, .. }) => (
            op.columnas_usadas()
                .into_iter()
                .filter(|c| *c != nombre)
                .map(str::to_owned)
                .collect(),
            Some(nombre.clone()),
        ),
        Some(op) => (
            op.columnas_usadas()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            None,
        ),
        None => (Vec::new(), None),
    };
    if let Some(p) = &sel_paso {
        usadas.extend(
            p.y.iter()
                .flat_map(|op| op.columnas_usadas().into_iter().map(str::to_string)),
        );
    }
    let resaltada = app.columna_resaltada.clone();
    let fondo_col = |col: &str| -> Option<egui::Color32> {
        if creada.as_deref() == Some(col) || resaltada.as_deref() == Some(col) {
            Some(tema::RESALTE)
        } else if usadas.iter().any(|u| u == col) {
            Some(tema::COLUMNA_USADA)
        } else {
            None
        }
    };
    // Explicación por fila (solo con la página vigente del propio paso:
    // valores del motor).
    let op = match sel_paso.as_ref().map(|p| &p.op) {
        Some(op @ Operacion::Filtrar { .. }) => op,
        _ => &paso.op,
    };
    let propia = sel_paso.as_ref().is_none_or(|p| p.y.is_empty())
        && vigente
        && (!seleccion_es_media || matches!(op, Operacion::Filtrar { .. }));
    let explicar: Option<Explicador> = match (op, propia) {
        (
            Operacion::Calcular {
                columna,
                operador,
                operando,
                nombre,
            },
            true,
        ) => {
            let entrada = pagina.columns.iter().position(|c| c == columna);
            let salida = pagina.columns.iter().position(|c| c == nombre);
            let simbolo = catalogo::simbolo_aritmetica(*operador);
            let op = *operador;
            let simple = operador.is_unary() || operador.is_model();
            let modelo = operador.is_model();
            let derecha: Option<Result<usize, f64>> = match operando {
                Operando::Modelo { .. } => Some(Err(0.0)),
                Operando::Numero(n) => Some(Err(*n)),
                Operando::Columna(otra) => pagina.columns.iter().position(|c| c == otra).map(Ok),
            };
            entrada.zip(salida).zip(derecha).map(|((e, s), d)| {
                let etiquetas = pagina.categories.get(&s).cloned();
                Box::new(move |r: &c::Row| {
                    if modelo {
                        return r.cells[s].map_or_else(
                            || crate::textos::tr("Sin predicción").to_owned(),
                            |v| {
                                if crate::textos::ingles() {
                                    format!(
                                        "Prediction = {}",
                                        etiquetas
                                            .as_ref()
                                            .and_then(|labels| labels.get(v as usize))
                                            .cloned()
                                            .unwrap_or_else(|| f.numero(v))
                                    )
                                } else {
                                    format!(
                                        "Predicción = {}",
                                        etiquetas
                                            .as_ref()
                                            .and_then(|labels| labels.get(v as usize))
                                            .cloned()
                                            .unwrap_or_else(|| f.numero(v))
                                    )
                                }
                            },
                        );
                    }
                    if let c::Arithmetic::MovingAverage { window } = op {
                        return explicar_ventana(window, r.cells[s], &f);
                    }
                    if simple {
                        return match (r.cells[e], r.cells[s]) {
                            (Some(x), Some(y)) => {
                                if crate::textos::ingles() {
                                    format!("{simbolo} ({}) = {}", f.numero(x), f.numero(y))
                                } else {
                                    format!("{simbolo}({}) = {}", f.numero(x), f.numero(y))
                                }
                            }
                            _ => crate::textos::tr("Sin dato").into(),
                        };
                    }
                    let valor_d = match d {
                        Ok(j) => r.cells.get(j).copied().flatten(),
                        Err(n) => Some(n),
                    };
                    formato::explicar_calculo(
                        &f,
                        r.cells.get(e).copied().flatten(),
                        simbolo,
                        valor_d,
                        r.cells.get(s).copied().flatten(),
                    )
                }) as Explicador
            })
        }
        (Operacion::Filtrar { columna, condicion }, true) => {
            let condicion = *condicion;
            pagina.columns.iter().position(|c| c == columna).map(|e| {
                Box::new(move |r: &c::Row| {
                    let dato = r.cells[e];
                    let valor = f.celda(dato);
                    match condicion.evaluar(dato) {
                        None => crate::textos::tr("Excluida · falta el dato").to_owned(),
                        Some(true) => {
                            if crate::textos::ingles() {
                                format!(
                                    "{} · complies",
                                    catalogo::texto_condicion(&valor, condicion, &f)
                                )
                            } else {
                                format!(
                                    "{} · cumple",
                                    catalogo::texto_condicion(&valor, condicion, &f)
                                )
                            }
                        }
                        Some(false) => {
                            if crate::textos::ingles() {
                                format!(
                                    "Excluded · {}",
                                    catalogo::texto_no_cumple(&valor, condicion, &f)
                                )
                            } else {
                                format!(
                                    "Excluida · {}",
                                    catalogo::texto_no_cumple(&valor, condicion, &f)
                                )
                            }
                        }
                    }
                }) as Explicador
            })
        }
        _ => None,
    };
    // Alineación por la coma decimal: cada columna rellena la parte
    // fraccionaria hasta la más larga de la página.
    let sep = if f.coma { ',' } else { '.' };
    let dimensiones: Vec<_> = (0..pagina.columns.len())
        .map(|j| {
            if pagina.categories.contains_key(&j) {
                let n = pagina
                    .rows
                    .iter()
                    .filter_map(|r| pagina.label(r, j))
                    .map(|s| s.chars().count())
                    .max()
                    .unwrap_or(0)
                    .max(pagina.columns[j].len());
                return (0, (n as f32 * 8.5 + 24.).clamp(110., 260.));
            }
            let valores = pagina
                .rows
                .iter()
                .filter_map(|row| row.cells.get(j).copied().flatten());
            dimensiones_columna(valores, &f, sep)
        })
        .collect();
    let alinear = |j: usize, v: f64| {
        let texto = f.numero(v);
        let decimales = texto.find(sep).map_or(0, |i| texto[i..].chars().count());
        format!(
            "{texto}{}",
            " ".repeat(dimensiones[j].0.saturating_sub(decimales))
        )
    };

    let alto_fila = ui.text_style_height(&egui::TextStyle::Body) + 8.0;
    let color_texto = if vigente {
        tema::TEXTO
    } else {
        tema::TEXTO_SUAVE
    };
    let ancho_total = ANCHO_FILA
        + dimensiones.iter().map(|d| d.1).sum::<f32>()
        + if explicar.is_some() {
            ANCHO_EXPLICACION
        } else {
            0.0
        };
    egui::ScrollArea::horizontal()
        .id_salt("vista_h")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_min_width(ancho_total);
            // Encabezados.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                celda(
                    ui,
                    ANCHO_FILA,
                    alto_fila,
                    t("vista.fila"),
                    Estilo::Cabecera,
                    true,
                    None,
                )
                .on_hover_text(t("vista.fila.ayuda"));
                for (j, col) in pagina.columns.iter().enumerate() {
                    celda(
                        ui,
                        dimensiones[j].1,
                        alto_fila,
                        col,
                        Estilo::Cabecera,
                        !pagina.categories.contains_key(&j),
                        fondo_col(col),
                    );
                }
                if explicar.is_some() {
                    celda(
                        ui,
                        ANCHO_EXPLICACION,
                        alto_fila,
                        t("vista.explicacion"),
                        Estilo::Cabecera,
                        false,
                        None,
                    );
                }
            });
            let (sep, _) = ui.allocate_exact_size(vec2(ancho_total, 1.0), Sense::hover());
            ui.painter().rect_filled(sep, 0.0, tema::BORDE);
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut scroll =
                egui::ScrollArea::vertical().id_salt(("vista_v", &objetivo, vista.offset));
            if app.grafico.centrar {
                if let Some(i) = pagina
                    .rows
                    .iter()
                    .position(|r| Some(r.id) == app.grafico.fila)
                {
                    scroll = scroll.vertical_scroll_offset(
                        i as f32 * (alto_fila + ui.spacing().item_spacing.y),
                    );
                }
                app.grafico.centrar = false;
            }
            scroll
                .auto_shrink([false, false])
                .max_height(ui.available_height())
                .show_rows(ui, alto_fila, pagina.rows.len(), |ui, rango| {
                    for i in rango {
                        let fila = &pagina.rows[i];
                        let fondo_par = if app.grafico.fila == Some(fila.id) {
                            Some(tema::ACENTO_SUAVE)
                        } else {
                            (i % 2 == 1).then_some(egui::Color32::from_rgb(0xF6, 0xF7, 0xF9))
                        };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if celda(
                                ui,
                                ANCHO_FILA,
                                alto_fila,
                                &fila.id.to_string(),
                                Estilo::Suave,
                                true,
                                fondo_par,
                            )
                            .interact(Sense::click())
                            .on_hover_text(crate::textos::tr("Seleccionar esta fila en el gráfico"))
                            .clicked()
                            {
                                app.grafico.fila = Some(fila.id);
                            }
                            for (j, col) in pagina.columns.iter().enumerate() {
                                let fondo = fondo_col(col).or(fondo_par);
                                match fila.cells.get(j).copied().flatten() {
                                    Some(_) if pagina.categories.contains_key(&j) => celda(
                                        ui,
                                        dimensiones[j].1,
                                        alto_fila,
                                        pagina.label(fila, j).unwrap_or_default(),
                                        Estilo::Numero(color_texto),
                                        false,
                                        fondo,
                                    ),
                                    Some(v) => celda(
                                        ui,
                                        dimensiones[j].1,
                                        alto_fila,
                                        &alinear(j, v),
                                        Estilo::Numero(color_texto),
                                        true,
                                        fondo,
                                    ),
                                    // Ausente: palabra en cursiva, no solo color.
                                    None => celda(
                                        ui,
                                        dimensiones[j].1,
                                        alto_fila,
                                        t("valor.ausente"),
                                        Estilo::Ausente,
                                        true,
                                        fondo,
                                    ),
                                };
                            }
                            if let Some(e) = &explicar {
                                celda(
                                    ui,
                                    ANCHO_EXPLICACION,
                                    alto_fila,
                                    &e(fila),
                                    Estilo::Explicacion,
                                    false,
                                    fondo_par,
                                );
                            }
                        });
                    }
                });
        });
}

#[derive(Clone, Copy)]
enum Estilo {
    Cabecera,
    Suave,
    Numero(egui::Color32),
    Ausente,
    Explicacion,
}

/// Celda pintada directamente (rápida y alineada) con nombre accesible.
fn celda(
    ui: &mut Ui,
    ancho: f32,
    alto: f32,
    texto: &str,
    estilo: Estilo,
    derecha: bool,
    fondo: Option<egui::Color32>,
) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ancho, alto), Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, texto.trim_end()));
    if !ui.is_rect_visible(rect) {
        return r;
    }
    if let Some(color) = fondo {
        ui.painter().rect_filled(rect, 0.0, color);
    }
    let (fuente, color) = match estilo {
        Estilo::Cabecera => (egui::FontId::proportional(14.0), tema::TEXTO),
        Estilo::Suave => (egui::FontId::monospace(13.0), tema::TEXTO_SUAVE),
        Estilo::Numero(c) => (egui::FontId::monospace(13.5), c),
        Estilo::Ausente => (egui::FontId::proportional(13.5), tema::AVISO),
        Estilo::Explicacion => (egui::FontId::monospace(13.0), tema::TEXTO_SUAVE),
    };
    let mut trabajo = egui::text::LayoutJob::simple_singleline(texto.to_owned(), fuente, color);
    if matches!(estilo, Estilo::Ausente) {
        trabajo.sections[0].format.italics = true;
    }
    let galeria = ui.painter().layout_job(trabajo);
    let interior = rect.shrink2(vec2(10.0, 0.0));
    let x = if derecha {
        interior.right() - galeria.size().x
    } else {
        interior.left()
    };
    let r = if galeria.size().x > interior.width() {
        r.on_hover_text(texto.trim_end())
    } else {
        r
    };
    let pos = egui::pos2(x, rect.center().y - galeria.size().y / 2.0);
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(pos, galeria, color);
    if matches!(estilo, Estilo::Cabecera) {
        // Cabecera en negrita simulada con un segundo trazo desplazado.
        let galeria =
            ui.painter()
                .layout_no_wrap(texto.to_owned(), egui::FontId::proportional(14.0), color);
        ui.painter()
            .with_clip_rect(rect.intersect(ui.clip_rect()))
            .galley(pos + vec2(0.4, 0.0), galeria, color);
    }
    r
}

fn paginacion(app: &mut App, ui: &mut Ui, total: u64) {
    let por_pagina = u64::from(FILAS_POR_PAGINA);
    let paginas = total.div_ceil(por_pagina).max(1);
    if paginas <= 1 {
        return;
    }
    if ui
        .add_enabled(
            app.pagina + 1 < paginas,
            egui::Button::new(t("vista.siguiente")),
        )
        .clicked()
    {
        app.pagina += 1;
    }
    ui.label(if crate::textos::ingles() {
        format!("of {paginas}")
    } else {
        format!("de {paginas}")
    });
    let mut numero = app.pagina + 1;
    let control = ui
        .add(
            egui::DragValue::new(&mut numero)
                .range(1..=paginas)
                .speed(0.1),
        )
        .on_hover_text(crate::textos::tr("Haz clic y escribe el número de página"));
    control.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::SpinButton,
            true,
            crate::textos::tr("Ir a la página"),
        )
    });
    if control.changed() {
        app.pagina = numero.saturating_sub(1).min(paginas - 1);
    }
    ui.label(crate::textos::tr("Página"));
    if ui
        .add_enabled(app.pagina > 0, egui::Button::new(t("vista.anterior")))
        .clicked()
    {
        app.pagina -= 1;
    }
}

/// «Descartadas: 1 no cumple · 1 sin dato» para un filtro.
fn descartes(app: &App, id: &str) -> Option<String> {
    match app.estado(id) {
        EstadoPaso::Vigente(c::Step::Filter {
            excluded_false,
            excluded_missing,
            ..
        }) => Some(tf(
            "vista.descartes",
            &[
                ("falsas", &app.formato.numero(excluded_false as f64)),
                ("ausentes", &app.formato.numero(excluded_missing as f64)),
            ],
        )),
        _ => None,
    }
}

fn dimensiones_columna(
    valores: impl Iterator<Item = f64>,
    f: &formato::Formato,
    sep: char,
) -> (usize, f32) {
    let (mut enteros, mut decimales) = (0, 0);
    for valor in valores {
        let s = f.numero(valor);
        let i = s.find(sep).unwrap_or(s.len());
        enteros = enteros.max(s[..i].chars().count());
        decimales = decimales.max(s[i..].chars().count());
    }
    (
        decimales,
        ANCHO_COL.max(24.0 + 9.0 * (enteros + decimales) as f32),
    )
}

fn explicar_ventana(window: u16, valor: Option<f64>, f: &formato::Formato) -> String {
    match valor {
        Some(x) => {
            if crate::textos::ingles() {
                format!("Average of {window} rows = {}", f.numero(x))
            } else {
                format!("Media de {window} filas = {}", f.numero(x))
            }
        }
        None => {
            if crate::textos::ingles() {
                format!("Data for {window} rows missing")
            } else {
                format!("Faltan datos para {window} filas")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cifras_largas_conservan_signo_y_decimales() {
        let f = formato::Formato::default();
        let (decimales, ancho) =
            dimensiones_columna([-1234567890123.0, 0.123456].into_iter(), &f, ',');
        assert_eq!(decimales, 7);
        assert!(ancho >= 21.0 * 9.0 + 20.0);
    }

    #[test]
    fn media_movil_indica_el_tamano_de_la_ventana() {
        let f = formato::Formato::default();
        assert_eq!(explicar_ventana(3, Some(2.5), &f), "Media de 3 filas = 2,5");
        assert!(explicar_ventana(7, None, &f).contains("7 filas"));
    }
}
