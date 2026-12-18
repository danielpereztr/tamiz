//! Panel derecho: «Parámetros» del paso seleccionado y «Explicación»
//! (la ficha contextual). Con la ficha fijada se ven ambas a la vez.

use crate::app::{App, Destino, caja_error};
use crate::biblioteca::Paleta;
use crate::catalogo;
use crate::documento::{Condicion, Medida, Operacion, Operando, PasoId};
use crate::ficha;
use crate::formato::parsear_numero;
use crate::iconos::{self, Icono};
use crate::sesion::{EstadoPaso, filas_paso};
use crate::tema;
use crate::textos::{t, tf};
use eframe::egui::{self, Id, Key, RichText, Ui};
use vs_contract as c;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pestana {
    Parametros,
    Explicacion,
    Studio,
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    pestanas(app, ui);
    ui.add_space(6.0);
    let fijada = app.ficha.as_ref().filter(|f| f.fijada).map(|f| f.id);
    if let (Some(id), Pestana::Parametros) = (fijada, app.pestana) {
        // Ficha fijada debajo de los parámetros: se edita con ella a la vista.
        let alto = (ui.available_height() * 0.5).max(180.0);
        egui::Panel::bottom("ficha_fijada")
            .resizable(true)
            .default_size(alto)
            .size_range(140.0..=ui.available_height().max(160.0) * 0.8)
            .frame(
                egui::Frame::new()
                    .fill(tema::panel())
                    .inner_margin(egui::Margin {
                        left: 0,
                        right: 0,
                        top: 8,
                        bottom: 0,
                    })
                    .stroke(egui::Stroke::new(1.0, tema::separador())),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("ficha_fijada_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| ficha::panel(app, ui, id));
            });
    }
    if app.pestana == Pestana::Studio {
        crate::studio::panel(app, ui);
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt(("inspector", app.pestana as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| match app.pestana {
            Pestana::Parametros => parametros(app, ui),
            Pestana::Explicacion => explicacion(app, ui),
            Pestana::Studio => unreachable!(),
        });
}

fn pestanas(app: &mut App, ui: &mut Ui) {
    egui::Frame::new()
        .fill(tema::panel_hundido())
        .corner_radius(8)
        .inner_margin(3)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.columns(3, |cols| {
                for (col, (pestana, clave)) in cols.iter_mut().zip([
                    (Pestana::Parametros, t("inspector.pestana.parametros")),
                    (Pestana::Explicacion, t("inspector.pestana.explicacion")),
                    (Pestana::Studio, "Chat"),
                ]) {
                    let activa = app.pestana == pestana;
                    let b = col.add_sized(
                        [col.available_width(), 28.0],
                        egui::Button::selectable(activa, clave),
                    );
                    if b.clicked() {
                        app.pestana = pestana;
                    }
                }
            });
        });
}

fn explicacion(app: &mut App, ui: &mut Ui) {
    let abierta = app.ficha.as_ref().map(|f| f.id);
    if abierta.is_none()
        && let Some(Operacion::Calcular { operador, .. }) = app
            .sel
            .as_deref()
            .and_then(|id| app.doc.paso(id))
            .map(|p| &p.op)
        && operador.is_model()
    {
        let en = crate::textos::ingles();
        ui.heading(catalogo::nombre_aritmetica(*operador));
        if let Some(m) = catalogo::MODELOS
            .iter()
            .find(|m| catalogo::nombre_aritmetica(m.1) == catalogo::nombre_aritmetica(*operador))
        {
            ui.label(crate::textos::tr(m.2));
        }
        ui.label(crate::textos::tr("X contiene las predictoras. Y es el resultado que quieres estimar. Cada quinta fila completa se reserva para validar."));
        if matches!(
            operador,
            c::Arithmetic::Neural { .. } | c::Arithmetic::Deep { .. }
        ) {
            ui.separator();
            ui.strong(if en {
                "Reading the weights"
            } else {
                "Cómo leer los pesos"
            });
            ui.label(if en{"Each hidden neuron sums its weighted inputs, adds a bias, then applies tanh. The output layer uses a linear sum. Weights belong to standardized inputs. Their magnitude alone does not measure importance."}else{"Cada neurona oculta suma sus entradas multiplicadas por sus pesos, añade un sesgo y aplica tanh. La salida usa una suma lineal. La red trabaja con datos estandarizados. Un peso grande por sí solo no mide la importancia de una variable."});
            ui.label(if en{"The learning curve shows training error. Compare validation RMSE against the baseline. Smaller is better."}else{"La curva muestra el error durante el entrenamiento. Compara el RMSE de validación con el de predecir la media. Cuanto menor sea el error, mejor."});
        }
        return;
    }
    let id = abierta.or_else(|| {
        app.sel
            .as_deref()
            .and_then(|s| app.doc.paso(s))
            .map(|p| p.op.id_catalogo())
    });
    match id {
        Some(id @ ("km" | "logrank" | "cox")) => crate::supervivencia::explain(ui, id),
        Some(id) => ficha::panel(app, ui, id),
        None => {
            ui.label(tema::titulo(t("explicacion.vacia.titulo")));
            ui.label(tema::meta(t("explicacion.vacia")));
        }
    }
}

fn parametros(app: &mut App, ui: &mut Ui) {
    let Some(id) = app.sel.clone().filter(|s| app.doc.paso(s).is_some()) else {
        ui.label(tema::titulo(t("inspector.titulo")));
        ui.add_space(4.0);
        ui.label(tema::meta(t("inspector.vacio")));
        return;
    };
    contenido(app, ui, &id);
}

fn contenido(app: &mut App, ui: &mut Ui, id: &str) {
    let paso = app.doc.paso(id).cloned().expect("paso seleccionado existe");
    let tipo = paso.op.tipo();
    let estado = app.estado(id);
    let op_id = paso.op.id_catalogo();
    let f = app.formato;

    let modelo = match paso.op {
        Operacion::Calcular { operador, .. } if operador.is_model() => Some(operador),
        _ => None,
    };
    // Cabecera: operación, categoría y «¿Qué hace?».
    ui.horizontal(|ui| {
        let estilo = match &paso.op {
            Operacion::Supervivencia(_) => Some((
                crate::supervivencia::family(),
                crate::supervivencia::color(),
                Icono::Media,
            )),
            Operacion::Contraste(q) => Some((
                if crate::textos::ingles() {
                    "Tests"
                } else {
                    "Contrastes"
                },
                crate::contrastes::color(q.kind),
                Icono::Media,
            )),
            _ => modelo.map(catalogo::familia),
        };
        if let Some((_, color, icono)) = estilo {
            let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(30.), egui::Sense::hover());
            ui.painter().rect_filled(r, 7., tema::tinte(color));
            iconos::pintar(ui.painter(), r.shrink(5.), icono, color);
        } else if let Some(spec) = catalogo::spec(op_id) {
            crate::biblioteca::icono_operacion(ui, spec, 32.0, true);
        }
        ui.vertical(|ui| {
            if let Some((family, color, _)) = estilo {
                ui.label(tema::seccion(family).color(color));
            } else if let Some(spec) = catalogo::spec(op_id) {
                ui.label(tema::seccion(t(catalogo::clave_categoria(spec.category))));
            }
            ui.label(tema::titulo(catalogo::titulo_paso(&paso.op, &f)));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if modelo.is_some() || matches!(paso.op, Operacion::Supervivencia(_)) {
                if iconos::boton_icono(ui, Icono::Ayuda, crate::textos::tr("Ayuda del modelo"))
                    .clicked()
                {
                    app.pestana = Pestana::Explicacion;
                }
                return;
            }
            let nombre = catalogo::nombre(op_id);
            if iconos::boton_icono(
                ui,
                Icono::Ayuda,
                &tf("biblioteca.que_hace", &[("op", nombre)]),
            )
            .clicked()
            {
                let foco = ui.memory(|m| m.focused());
                app.abrir_ficha(op_id, foco);
            }
        });
    });
    // Mantener estables los campos de cálculo mientras se corrige una expresión.
    let fallo = app.sesion.fallo(&app.doc, id);
    let editing_column = matches!(paso.op, Operacion::Calcular { .. });
    if let Some(fallo) = &fallo
        && !editing_column
    {
        ui.add_space(6.0);
        caja_error(app, ui, fallo);
    } else if !editing_column {
        aviso_estado(app, ui, id, &estado);
    }
    ui.add_space(4.0);
    acciones(app, ui, id, tipo.produce_tabla(), paso.entrada.is_some());
    ui.add_space(6.0);
    separador(ui);

    if let Operacion::Calcular {
        columna,
        operando: Operando::Modelo {
            objetivo, extras, ..
        },
        ..
    } = &paso.op
    {
        let en = crate::textos::ingles();
        let mut quitar = None;
        ui.horizontal_wrapped(|ui| {
            for (rol, n) in std::iter::once(columna)
                .chain(extras)
                .map(|n| ("X", n))
                .chain([("Y", objetivo)])
                .filter(|(_, n)| !n.is_empty())
            {
                let label = format!("{rol} · {}  ×", paso.nombre(n));
                if ui
                    .button(label)
                    .on_hover_text(if en {
                        "Disconnect this input"
                    } else {
                        "Desconectar esta entrada"
                    })
                    .clicked()
                {
                    quitar = Some(n.clone());
                }
            }
        });
        if let Some(n) = quitar {
            app.editar(|doc| {
                let p = doc.paso_mut(id).unwrap();
                if let Operacion::Calcular {
                    columna,
                    operando:
                        Operando::Modelo {
                            objetivo,
                            extras,
                            enlace,
                        },
                    ..
                } = &mut p.op
                {
                    if n == *objetivo {
                        objetivo.clear()
                    } else if n == *columna {
                        *enlace = None;
                        *columna = if extras.is_empty() {
                            String::new()
                        } else {
                            extras.remove(0)
                        };
                    } else {
                        extras.retain(|v| v != &n);
                    }
                    p.enlaces.remove(&n);
                    p.alias.remove(&n);
                    if objetivo.is_empty() && columna.is_empty() {
                        p.entrada = None;
                    }
                }
            });
            return;
        }
    }
    if paso.pendiente() && !matches!(paso.op, Operacion::Supervivencia(_)) {
        ui.strong(crate::textos::tr("Conecta las variables"));
        if paso.entrada.is_none() {
            ui.label(if crate::textos::ingles() {
                "Use the outputs of Select variables, a calculation or a new table."
            } else {
                "Usa las salidas de Elegir variables, un cálculo o una tabla creada."
            });
        }
        ui.label(crate::textos::tr("Arrastra una predictora a X y la variable que quieres predecir a Y, en cualquier orden."));
        if let Some(op) = modelo
            && let Some(m) = catalogo::MODELOS
                .iter()
                .find(|m| catalogo::nombre_aritmetica(m.1) == catalogo::nombre_aritmetica(op))
        {
            ui.label(tema::meta(crate::textos::tr(m.2)));
        }
        if paso.entrada.is_some()
            && ui
                .button(crate::textos::tr("Desconectar entradas"))
                .clicked()
        {
            vaciar_modelo(app, id)
        }
        return;
    }
    let mut nombres = paso.op.columnas_usadas();
    if matches!(paso.op, Operacion::Calcular { .. }) {
        nombres.pop();
    }
    if !nombres.is_empty()
        && !matches!(
            paso.op,
            Operacion::Filtrar { .. }
                | Operacion::Categoria { .. }
                | Operacion::Tabla {
                    modo: c::Shape::Long | c::Shape::Sort | c::Shape::Complete | c::Shape::Distinct,
                    ..
                }
        )
    {
        ui.collapsing(crate::textos::tr("Nombres de las conexiones"), |ui| {
            for col in nombres {
                if ui
                    .button(if crate::textos::ingles() {
                        format!("Rename · {}", paso.nombre(col))
                    } else {
                        format!("Renombrar · {}", paso.nombre(col))
                    })
                    .clicked()
                {
                    app.renombrar = Some((id.into(), col.into(), paso.nombre(col).into()));
                }
            }
        });
    }
    if let Operacion::Calcular {
        operador,
        operando: Operando::Modelo { objetivo, .. },
        ..
    } = &paso.op
    {
        let mut continuar = false;
        ui.horizontal_wrapped(|ui| {
            if matches!(operador, c::Arithmetic::Linear)
                && let EstadoPaso::Vigente(c::Step::Model { report, .. }) = &estado
            {
                resumen_lineal(ui, id, paso.nombre(objetivo), report, &f);
            }
            continuar = ui
                .button(crate::textos::tr("Nueva tabla vacía"))
                .on_hover_text(crate::textos::tr(
                    "Conecta la predicción y las variables que quieras conservar.",
                ))
                .clicked();
        });
        if ui
            .small_button(crate::textos::tr("Desconectar entradas"))
            .clicked()
        {
            vaciar_modelo(app, id);
            return;
        }
        if continuar {
            app.crear_paso(&Destino::Despues(id.into()), "assemble");
            app.encuadrar = true;
            return;
        }
    } else if !matches!(paso.op, Operacion::Supervivencia(_))
        && paso.entrada.is_some()
        && paso.op.id_catalogo() != "assemble"
    {
        entrada(app, ui, id);
        ui.add_space(6.0);
    }

    let enfocar = std::mem::take(&mut app.enfocar_inspector);
    match &paso.op {
        Operacion::Tabla { modo, columnas } => configurar_tabla(app, ui, id, *modo, columnas),
        Operacion::Supervivencia(q) => {
            let mut updated = q.clone();
            if let Some(source) = &paso.entrada {
                crate::supervivencia::config(
                    ui,
                    &mut updated,
                    app.doc.numericas(source),
                    app.doc.columnas_salida(source),
                );
            }
            if updated != *q {
                set_op(app, id, |op| *op = Operacion::Supervivencia(updated));
                return;
            }
        }
        Operacion::Contraste(q) => {
            if let Some(new) = crate::contrastes::panel(app, ui, id, q, &estado) {
                set_op(app, id, |op| *op = Operacion::Contraste(new));
                return;
            }
        }
        Operacion::Par { x, y, .. } => {
            for (eje, col) in [("X", x), ("Y", y)] {
                ui.label(format!("Variable {eje}"));
                if let Some(nueva) = bloque_columna(app, ui, id, eje, col, false) {
                    set_op(app, id, |op| {
                        if let Operacion::Par { x, y, .. } = op {
                            if eje == "X" { *x = nueva } else { *y = nueva }
                        }
                    });
                }
            }
            if let EstadoPaso::Vigente(c::Step::Pair {
                value, n, missing, ..
            }) = &estado
            {
                ui.heading(f.numero(*value));
                ui.label(if crate::textos::ingles() {
                    format!("{n} complete pairs · {missing} omitted")
                } else {
                    format!("{n} pares completos · {missing} omitidos")
                });
            }
        }
        Operacion::Fuente => fuente(app, ui),
        Operacion::Calcular { .. } => calcular(app, ui, id, enfocar),
        Operacion::Categoria { .. } | Operacion::Filtrar { .. } => filtrar(app, ui, id, enfocar),
        Operacion::Resumir { .. } => resumir(app, ui, id, enfocar),
    }

    if let EstadoPaso::Vigente(step) = &estado {
        if let c::Step::Model { report, .. } = step
            && report.confusion.is_none()
            && report.multiclass.is_none()
        {
            if ui
                .button(if crate::textos::ingles() {
                    "Copy chart"
                } else {
                    "Copiar gráfico"
                })
                .clicked()
            {
                crate::figura::copiar(app, report, &paso.visible());
            }
        } else {
            crate::copiar::botones(app, ui, "resultado", |app| {
                crate::copiar::Tabla::resultado(step, &paso.visible(), &app.formato)
            });
        }
    }
    if editing_column {
        if let Some(fallo) = &fallo {
            caja_error(app, ui, fallo);
        } else {
            aviso_estado(app, ui, id, &estado);
        }
    }
    if let EstadoPaso::Bloqueado { causa } = &estado {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(t("inspector.bloqueado")).color(tema::texto_suave()));
            if ui
                .link(tf("accion.editar_paso", &[("paso", &nombre(app, causa))]))
                .clicked()
            {
                app.seleccionar(Some(causa.clone()));
            }
        });
    }

    ui.add_space(10.0);
    avanzado(app, ui, id, &estado);
}

fn separador(ui: &mut Ui) {
    let (r, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, tema::separador());
}

pub fn nombre(app: &App, id: &str) -> String {
    app.doc
        .paso(id)
        .map(|p| catalogo::titulo_paso(&p.op, &app.formato))
        .unwrap_or_else(|| id.to_owned())
}

/// Solo se avisa cuando hay algo que contar: calculando, desactualizado o
/// error. Un resultado vigente no lleva etiqueta.
fn aviso_estado(app: &App, ui: &mut Ui, id: &str, estado: &EstadoPaso) {
    if matches!(estado, EstadoPaso::Vigente(_)) {
        return;
    }
    let (icono, color, fondo) = tema::estado(estado);
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(fondo)
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if matches!(estado, EstadoPaso::Ejecutando { .. }) {
                    ui.add(egui::Spinner::new().size(14.0).color(color));
                } else {
                    iconos::en_linea(ui, icono, color);
                }
                ui.label(RichText::new(crate::lienzo::texto_estado(app, id, estado)).color(color));
            });
        });
    if matches!(estado, EstadoPaso::Obsoleto(_)) {
        ui.label(tema::meta(t("inspector.obsoleto")).color(tema::aviso()));
    }
}

fn acciones(app: &mut App, ui: &mut Ui, id: &str, produce_tabla: bool, tiene_entrada: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        if produce_tabla
            && iconos::boton(ui, Icono::Mas, t("inspector.anadir"))
                .on_hover_text(t("inspector.anadir.ayuda"))
                .clicked()
        {
            app.paleta = Some(Paleta::nueva(Destino::Despues(id.to_owned()), None));
        }
        let disponible = !app.guardando()
            && matches!(app.estado(id), EstadoPaso::Vigente(_))
            && (!produce_tabla || !app.doc.columnas_salida(id).is_empty());
        ui.add_enabled_ui(disponible, |ui| {
            ui.menu_button(crate::textos::tr("Exportar"), |ui| {
                for (label, ext) in [
                    ("CSV (.csv)", "csv"),
                    ("Excel (.xlsx)", "xlsx"),
                    ("R (.rds)", "rds"),
                    ("Stata (.dta)", "dta"),
                    ("SPSS (.sav)", "sav"),
                ] {
                    if ui.button(label).clicked() {
                        ui.close();
                        app.exportar_nodo(id, ext);
                    }
                }
            })
            .response
            .on_hover_text("Excel, R, Stata, SPSS");
        });
        if tiene_entrada {
            if iconos::boton_icono(ui, Icono::Flecha, t("inspector.insertar")).clicked() {
                app.paleta = Some(Paleta::nueva(Destino::Antes(id.to_owned()), None));
            }
            if iconos::boton_icono(ui, Icono::Duplicar, t("inspector.duplicar")).clicked() {
                app.duplicar(id);
            }
        }
        if iconos::boton_icono(ui, Icono::Borrar, t("inspector.borrar")).clicked() {
            app.pedir_borrado(id);
        }
    });
}

fn entrada(app: &mut App, ui: &mut Ui, id: &str) {
    let actual = app
        .doc
        .paso(id)
        .and_then(|p| p.entrada.clone())
        .unwrap_or_default();
    let candidatas: Vec<PasoId> = app
        .doc
        .orden()
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| p != id && !app.doc.es_ancestro(id, p))
        .filter(|p| app.doc.paso(p).is_some_and(|x| x.op.tipo().produce_tabla()))
        .collect();
    let etiqueta = |app: &App, p: &str| format!("{} — {}", nombre(app, p), app.resumen(p));
    let mut elegida = actual.clone();
    ui.horizontal(|ui| {
        ui.label(tema::meta(t("inspector.entrada")));
        egui::ComboBox::from_id_salt(("entrada", id))
            .selected_text(etiqueta(app, &actual))
            .truncate()
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for p in &candidatas {
                    ui.selectable_value(&mut elegida, p.clone(), etiqueta(app, p));
                }
            })
            .response
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::ComboBox, true, t("inspector.entrada"))
            });
    });
    if elegida != actual {
        let id = id.to_owned();
        app.editar(|d| {
            let _ = d.reconectar(&id, &elegida);
        });
    }
}

fn fuente(app: &mut App, ui: &mut Ui) {
    let Some(d) = app.doc.dataset.clone() else {
        return;
    };
    egui::Grid::new("fuente")
        .num_columns(2)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            ui.label(tema::meta(t("importar.archivo")));
            ui.label(&d.nombre);
            ui.end_row();
            ui.label(tema::meta(t("importar.filas")));
            ui.label(app.formato.numero(d.filas as f64));
            ui.end_row();
            for col in &d.columnas {
                ui.label(RichText::new(&col.nombre).color(tema::texto()));
                ui.label(tema::meta(tf(
                    "inspector.columna_ausentes",
                    &[("n", &app.formato.numero(col.ausentes as f64))],
                )));
                ui.end_row();
            }
        });
    ui.add_space(4.0);
    ui.label(tema::meta(t("inspector.fuente.nota")));
    if iconos::boton(ui, Icono::Abrir, t("inspector.fuente.cambiar")).clicked() {
        app.examinar();
    }
}

/// Rótulo de un bloque de parámetros.
fn rotulo(ui: &mut Ui, clave: &str) {
    ui.add_space(4.0);
    ui.label(tema::seccion(t(clave)));
}

/// Selector de columna de la entrada.
fn bloque_columna(
    app: &mut App,
    ui: &mut Ui,
    id: &str,
    campo: &str,
    actual: &str,
    enfocar: bool,
) -> Option<String> {
    let mut columnas = app.doc.columnas_entrada(id);
    if campo != "columna" && campo != "clase" {
        columnas.retain(|v| app.doc.etiquetas_en(id, v).is_none());
    }
    let mut elegida = actual.to_owned();
    let existe = columnas.iter().any(|c| c == actual);
    let r = egui::ComboBox::from_id_salt(("columna", id, campo))
        .selected_text(tema::expresion(actual).color(if existe {
            tema::acento_oscuro()
        } else {
            tema::error()
        }))
        .width(130.0)
        .show_ui(ui, |ui| {
            for c in &columnas {
                ui.selectable_value(&mut elegida, c.clone(), c);
            }
        });
    r.response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::ComboBox,
            true,
            tf("inspector.columna.nombre", &[("columna", actual)]),
        )
    });
    if enfocar {
        r.response.request_focus();
    }
    if r.response.has_focus() {
        // Como un selector nativo: ↑/↓ cambian la columna sin abrir la lista.
        app.selector_con_foco = true;
        if let Some(nueva) = flechas(ui, r.response.id, &columnas, &elegida) {
            elegida = nueva;
        }
    }
    if r.response.hovered() || r.response.has_focus() {
        app.columna_resaltada = Some(actual.to_owned());
    }
    (elegida != actual).then_some(elegida)
}

/// ↑/↓ sobre un selector con foco: valor anterior o siguiente de `opciones`.
fn flechas<T: PartialEq + Clone>(
    ui: &mut Ui,
    control: Id,
    opciones: &[T],
    actual: &T,
) -> Option<T> {
    // Las flechas verticales son del selector, no de la navegación de foco.
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            control,
            egui::EventFilter {
                vertical_arrows: true,
                ..Default::default()
            },
        )
    });
    let (arriba, abajo) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
            i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
        )
    });
    if !(arriba || abajo) || opciones.is_empty() {
        return None;
    }
    let i = opciones.iter().position(|o| o == actual).unwrap_or(0);
    let j = if abajo {
        (i + 1).min(opciones.len() - 1)
    } else {
        i.saturating_sub(1)
    };
    Some(opciones[j].clone())
}

/// Selector compacto de operador con su nombre accesible.
fn bloque_opcion<T: PartialEq + Copy>(
    app: &mut App,
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    nombre: &str,
    actual: T,
    opciones: &[(T, String, &str)],
) -> Option<T> {
    let mut elegido = actual;
    let texto = opciones
        .iter()
        .find(|(v, ..)| *v == actual)
        .map(|(_, s, _)| s.clone())
        .unwrap_or_default();
    let r = egui::ComboBox::from_id_salt(id)
        .selected_text(tema::expresion(texto).size(15.0))
        .width(64.0)
        .show_ui(ui, |ui| {
            for (v, simbolo, ayuda) in opciones {
                ui.selectable_value(
                    &mut elegido,
                    *v,
                    if crate::textos::ingles() {
                        format!("{simbolo} {ayuda}")
                    } else {
                        format!("{simbolo}   {ayuda}")
                    },
                );
            }
        });
    r.response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, nombre));
    if r.response.has_focus() {
        app.selector_con_foco = true;
        let valores: Vec<T> = opciones.iter().map(|(v, ..)| *v).collect();
        if let Some(v) = flechas(ui, r.response.id, &valores, &elegido) {
            elegido = v;
        }
    }
    (elegido != actual).then_some(elegido)
}

/// Campo numérico que acepta coma o punto, con ↑/↓ para ajustar de uno en uno.
fn bloque_numero(
    app: &mut App,
    ui: &mut Ui,
    id: &str,
    campo: &str,
    valor: f64,
    nombre: &str,
) -> Option<(f64, Id)> {
    let clave = format!("{id}:{campo}");
    let control = Id::unique(("numero", &clave));
    let mut texto = app
        .borradores
        .get(&clave)
        .cloned()
        .unwrap_or_else(|| app.formato.editable(valor));
    let r = ui.add(
        egui::TextEdit::singleline(&mut texto)
            .id(control)
            .desired_width(72.0)
            .align(egui::Align2::RIGHT_CENTER)
            .font(egui::TextStyle::Monospace),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, nombre));
    let r = r.on_hover_text(t("inspector.numero.ayuda"));
    let mut nuevo = None;
    if r.has_focus() {
        let (arriba, abajo) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
            )
        });
        if arriba || abajo {
            let base = parsear_numero(&texto).unwrap_or(valor);
            let v = if arriba { base + 1.0 } else { base - 1.0 };
            texto = app.formato.editable(v);
            nuevo = Some(v);
        }
    }
    let valido = parsear_numero(&texto);
    if r.changed() {
        nuevo = valido;
    }
    if r.has_focus() || valido.is_none() {
        app.borradores.insert(clave.clone(), texto.clone());
    } else {
        app.borradores.remove(&clave);
    }
    if r.lost_focus() {
        app.fin_edicion(control);
        if valido.is_some() {
            app.borradores.remove(&clave);
        }
    }
    if valido.is_none() {
        ui.colored_label(tema::error(), t("inspector.numero.invalido"));
    }
    nuevo.filter(|v| *v != valor).map(|v| (v, control))
}

fn formula(ui: &mut Ui, texto: &str) {
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(tema::panel_hundido())
        .stroke(egui::Stroke::new(1.0, tema::borde()))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(tema::meta(t("inspector.formula")));
                ui.label(tema::expresion(texto));
            });
        });
}

fn set_op(app: &mut App, id: &str, f: impl FnOnce(&mut Operacion)) {
    let id = id.to_owned();
    app.editar(|d| {
        if let Some(p) = d.paso_mut(&id) {
            f(&mut p.op);
        }
    });
}

fn set_op_agrupado(app: &mut App, id: &str, control: Id, f: impl FnOnce(&mut Operacion)) {
    let id = id.to_owned();
    app.editar_agrupado(Some(control), |d| {
        if let Some(p) = d.paso_mut(&id) {
            f(&mut p.op);
        }
    });
}

// ── Calcular ────────────────────────────────────────────────────────────

fn calcular(app: &mut App, ui: &mut Ui, id: &str, enfocar: bool) {
    let Some(Operacion::Calcular {
        columna,
        operador,
        operando,
        nombre: nueva,
    }) = app.doc.paso(id).map(|p| p.op.clone())
    else {
        return;
    };
    let mut renombrar = |ui: &mut Ui| {
        rotulo(ui, "inspector.calcular.nombre");
        let nombre_id = Id::unique(("nombre", id));
        let mut texto = nueva.clone();
        let r = ui.add(
            egui::TextEdit::singleline(&mut texto)
                .id(nombre_id)
                .desired_width(ui.available_width().min(220.0))
                .font(egui::TextStyle::Monospace),
        );
        if enfocar {
            r.request_focus();
        }
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::TextInput, true, t("inspector.calcular.nombre"))
        });
        if r.changed() && !texto.trim().is_empty() {
            let id = id.to_owned();
            let nuevo = texto.trim().to_owned();
            app.editar_agrupado(Some(nombre_id), |d| {
                if let Some(Operacion::Calcular { nombre, .. }) = d.paso_mut(&id).map(|p| &mut p.op)
                {
                    *nombre = nuevo;
                }
            });
        }
        if r.lost_focus() {
            app.fin_edicion(nombre_id);
        }
        if texto.trim().is_empty() {
            ui.colored_label(tema::error(), t("inspector.calcular.nombre_vacio"));
        }
    };
    if operador.is_model() {
        ui.push_id(id, |ui| {
            ui.collapsing(
                if crate::textos::ingles() {
                    format!("Output · {nueva}")
                } else {
                    format!("Salida · {nueva}")
                },
                &mut renombrar,
            );
        });
    } else {
        renombrar(ui);
    }
    let cambiar = |app: &mut App, nuevo: c::Arithmetic| {
        set_op(app, id, |op| {
            if let Operacion::Calcular {
                operador, operando, ..
            } = op
            {
                if nuevo.is_unary() {
                    *operando = Operando::Numero(1.0);
                }
                *operador = nuevo;
            }
        });
    };
    let mut editar_entradas = |ui: &mut Ui| {
        if operador.is_model() {
            ui.label(tema::seccion(crate::textos::tr("Predictora principal X")));
        } else {
            rotulo(ui, "inspector.calcular.titulo");
        }
        ui.horizontal_wrapped(|ui| {
            if !operador.is_model() {
                ui.label(tema::expresion(format!("{nueva} =")));
            }
            if let Operando::Modelo {
                enlace: Some(e),
                objetivo,
                ..
            } = &operando
            {
                ui.strong(app.doc.paso(id).unwrap().nombre(&columna));
                if ui.button(crate::textos::tr("Usar X local")).clicked()
                    && let Some(x) = app
                        .doc
                        .columnas_entrada(id)
                        .into_iter()
                        .find(|v| v != objetivo && app.doc.etiquetas_en(id, v).is_none())
                {
                    set_op(app, id, |op| {
                        if let Operacion::Calcular {
                            columna,
                            operando: Operando::Modelo { enlace, extras, .. },
                            ..
                        } = op
                        {
                            extras.retain(|v| v != &x);
                            *columna = x;
                            *enlace = None;
                        }
                    });
                }
                let origen = app.doc.numericas(&e.origen);
                let comunes = app
                    .doc
                    .columnas_entrada(id)
                    .into_iter()
                    .filter(|v| v != &e.variable && v != objetivo && origen.contains(v))
                    .collect::<Vec<_>>();
                let mut nuevo = e.clone();
                let mut selector = |label: &str, valor: &mut String, lista: &[String]| {
                    ui.end_row();
                    ui.label(label);
                    egui::ComboBox::from_id_salt((id, label))
                        .selected_text(if valor.is_empty() {
                            crate::textos::tr("Elegir…")
                        } else {
                            valor.as_str()
                        })
                        .width(215.)
                        .show_ui(ui, |ui| {
                            for v in lista {
                                ui.selectable_value(valor, v.clone(), v);
                            }
                        })
                        .response
                        .widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, label)
                        });
                };
                selector(
                    crate::textos::tr("Emparejar por"),
                    &mut nuevo.clave,
                    &comunes,
                );
                if let Some((campo, valor)) = &mut nuevo.unidad {
                    selector(
                        crate::textos::tr("Unidad común"),
                        valor,
                        app.doc.etiquetas_en(id, campo).unwrap_or_default(),
                    );
                }
                if &nuevo != e {
                    set_op(app, id, |op| {
                        if let Operacion::Calcular {
                            operando: Operando::Modelo { enlace, .. },
                            ..
                        } = op
                        {
                            *enlace = Some(nuevo)
                        }
                    });
                }
            } else {
                if let Some(c) = bloque_columna(app, ui, id, "izquierda", &columna, false) {
                    set_op(app, id, |op| {
                        if let Operacion::Calcular {
                            columna, operando, ..
                        } = op
                        {
                            if let Operando::Modelo {
                                objetivo, extras, ..
                            } = operando
                            {
                                if *objetivo == c {
                                    *objetivo = columna.clone();
                                }
                                extras.retain(|v| v != &c);
                            }
                            *columna = c
                        }
                    });
                }
                if !operador.is_model() {
                    let opciones: Vec<_> = c::ARITHMETIC_OPERATORS
                        .iter()
                        .filter(|o| !o.is_model())
                        .map(|o| {
                            (
                                if std::mem::discriminant(o) == std::mem::discriminant(&operador)
                                    || matches!(
                                        (o, operador),
                                        (c::Arithmetic::Neural { .. }, c::Arithmetic::Deep { .. })
                                    )
                                {
                                    operador
                                } else {
                                    *o
                                },
                                catalogo::simbolo_aritmetica(*o).to_owned(),
                                catalogo::nombre_aritmetica(*o),
                            )
                        })
                        .collect();
                    if let Some(o) = bloque_opcion(
                        app,
                        ui,
                        ("operador", id),
                        t("inspector.calcular.operador"),
                        operador,
                        &opciones,
                    ) {
                        cambiar(app, o);
                    }
                }
            }
            if operador.is_unary() {
                return;
            }
            if operador.is_model() {
                ui.end_row();
                let pais = app.doc.filtro_categoria(id, "geo");
                ui.label(tema::seccion(&pais.map_or_else(
                    || crate::textos::tr("Objetivo Y").to_string(),
                    |p| {
                        if crate::textos::ingles() {
                            format!("Outcome Y · {p}")
                        } else {
                            format!("Objetivo Y · {p}")
                        }
                    },
                )));
                if !matches!(operando, Operando::Columna(_) | Operando::Modelo { .. }) {
                    ui.label(crate::textos::tr("Se necesitan dos columnas numéricas."));
                    return;
                }
            }
            match &operando {
                Operando::Numero(n) => {
                    let etiqueta = if operador == c::Arithmetic::Multiply {
                        t("inspector.calcular.factor")
                    } else {
                        t("inspector.calcular.numero")
                    };
                    if let Some((v, control)) = bloque_numero(app, ui, id, "factor", *n, etiqueta) {
                        set_op_agrupado(app, id, control, |op| {
                            if let Operacion::Calcular { operando, .. } = op {
                                *operando = Operando::Numero(v)
                            }
                        });
                    }
                }
                Operando::Modelo { objetivo, .. } => {
                    if let Some(y) = bloque_columna(
                        app,
                        ui,
                        id,
                        if operador == c::Arithmetic::Multinomial {
                            "clase"
                        } else {
                            "derecha"
                        },
                        objetivo,
                        false,
                    ) {
                        set_op(app, id, |op| {
                            if let Operacion::Calcular {
                                columna,
                                operando:
                                    Operando::Modelo {
                                        objetivo, extras, ..
                                    },
                                ..
                            } = op
                            {
                                if *columna == y {
                                    *columna = objetivo.clone();
                                }
                                extras.retain(|v| v != &y);
                                *objetivo = y;
                            }
                        });
                    }
                }
                Operando::Columna(otra) => {
                    if let Some(c) = bloque_columna(app, ui, id, "derecha", otra, false) {
                        set_op(app, id, |op| {
                            if let Operacion::Calcular { operando, .. } = op {
                                *operando = Operando::Columna(c)
                            }
                        });
                    }
                }
            }
        });
    };
    if matches!(&operando, Operando::Modelo { enlace: None, .. }) {
        egui::CollapsingHeader::new(if crate::textos::ingles() {
            "Edit X and Y"
        } else {
            "Editar X e Y"
        })
        .id_salt(("xy", id))
        .show(ui, editar_entradas);
    } else {
        editar_entradas(ui);
    }
    if operador.is_model() {
        let mut count = 1;
        if let Operando::Modelo {
            objetivo, extras, ..
        } = &operando
        {
            count += extras.len();
            egui::CollapsingHeader::new(if crate::textos::ingles() {
                format!("Other inputs · {count}")
            } else {
                format!("Otras entradas · {count}")
            })
            .id_salt(("extras", id))
            .show(ui, |ui| {
                ui.label(crate::textos::tr(
                    "Cada columna marcada aporta información para predecir el mismo objetivo.",
                ));
                egui::ScrollArea::vertical()
                    .id_salt(("predictores", id))
                    .max_height(150.0)
                    .show(ui, |ui| {
                        for name in app.doc.columnas_entrada(id) {
                            if app.doc.etiquetas_en(id, &name).is_some() {
                                continue;
                            }
                            if name == columna || &name == objetivo {
                                continue;
                            }
                            let mut active = extras.contains(&name);
                            if ui
                                .add_enabled(
                                    active
                                        || count < 12
                                        || matches!(
                                            operador,
                                            c::Arithmetic::Linear | c::Arithmetic::Ridge { .. }
                                        ),
                                    egui::Checkbox::new(&mut active, &name),
                                )
                                .changed()
                            {
                                set_op(app, id, |op| {
                                    if let Operacion::Calcular {
                                        operando: Operando::Modelo { extras, .. },
                                        ..
                                    } = op
                                    {
                                        if active {
                                            extras.push(name);
                                        } else {
                                            extras.retain(|v| v != &name);
                                        }
                                    }
                                });
                            }
                        }
                    });
            });
        }
        match operador {
            c::Arithmetic::Multinomial => {
                ui.label(crate::textos::tr(
                    "Y admite de 3 a 16 clases. La salida es la clase de mayor probabilidad.",
                ));
            }
            c::Arithmetic::Ridge { mut lambda } => {
                if ui
                    .add(
                        egui::Slider::new(&mut lambda, 1..=1000)
                            .logarithmic(true)
                            .text(crate::textos::tr("Penalización λ")),
                    )
                    .changed()
                {
                    cambiar(app, c::Arithmetic::Ridge { lambda });
                }
                ui.label(crate::textos::tr("Se penalizan los coeficientes de las X estandarizadas. La constante queda libre."));
            }
            c::Arithmetic::Neighbors { mut k } => {
                if ui
                    .add(egui::Slider::new(&mut k, 1..=51).text(crate::textos::tr("Vecinos")))
                    .changed()
                {
                    cambiar(app, c::Arithmetic::Neighbors { k });
                }
                ui.label(crate::textos::tr(
                    "Media de los k vecinos por distancia euclídea con X estandarizadas.",
                ));
            }
            c::Arithmetic::Logistic { mut threshold } => {
                ui.label(crate::textos::tr("Y debe valer 0 o 1. La columna nueva contiene la probabilidad estimada de la clase 1."));
                if ui
                    .add(
                        egui::Slider::new(&mut threshold, 0..=100)
                            .suffix(" %")
                            .text(crate::textos::tr("Umbral")),
                    )
                    .changed()
                {
                    cambiar(app, c::Arithmetic::Logistic { threshold });
                }
                ui.label(crate::textos::tr(
                    "Una probabilidad igual o superior al umbral cuenta como clase 1 en la matriz.",
                ));
            }
            c::Arithmetic::Neural {
                mut hidden,
                mut epochs,
            }
            | c::Arithmetic::Deep {
                mut hidden,
                mut epochs,
                ..
            } => {
                let mut second = if let c::Arithmetic::Deep { second, .. } = operador {
                    second
                } else {
                    0
                };
                let mut two = second > 0;
                let mut changed = ui
                    .checkbox(&mut two, crate::textos::tr("Segunda capa oculta"))
                    .changed();
                if two && second == 0 {
                    second = 4;
                }
                let mut widths = vec![count, hidden as usize];
                if two {
                    widths.push(second as usize);
                }
                widths.push(1);
                arquitectura(ui, &widths);
                ui.label(if crate::textos::ingles() {
                    format!(
                        "{count} inputs · {hidden} tanh neurons{} · 1 output",
                        if two {
                            format!(" + {second}")
                        } else {
                            String::new()
                        }
                    )
                } else {
                    format!(
                        "{count} entradas · {hidden} neuronas tanh{} · 1 salida",
                        if two {
                            format!(" + {second}")
                        } else {
                            String::new()
                        }
                    )
                });
                changed |= ui
                    .add(egui::Slider::new(&mut hidden, 1..=16).text(crate::textos::tr("Neuronas")))
                    .changed();
                if two {
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut second, 1..=16)
                                .text(crate::textos::tr("Capa 2")),
                        )
                        .changed();
                }
                changed |= ui
                    .add(egui::Slider::new(&mut epochs, 1..=500).text(crate::textos::tr("Épocas")))
                    .changed();
                if changed {
                    cambiar(
                        app,
                        if two {
                            c::Arithmetic::Deep {
                                hidden,
                                second,
                                epochs,
                            }
                        } else {
                            c::Arithmetic::Neural { hidden, epochs }
                        },
                    );
                }
                ui.label(tema::meta(crate::textos::tr("Cada época recorre el entrenamiento. Compara el error de validación al cambiar la arquitectura.")));
            }
            _ => {}
        }
        ui.label(tema::meta(crate::textos::tr("Se reserva cada quinta fila completa para validar. El orden de las filas influye en el resultado.")));
    } else if operador.is_unary() {
        if let c::Arithmetic::MovingAverage { mut window } = operador
            && ui
                .add(egui::Slider::new(&mut window, 2..=365).text(crate::textos::tr("Filas")))
                .changed()
        {
            cambiar(app, c::Arithmetic::MovingAverage { window });
        }
        ui.label(match operador {
            c::Arithmetic::Standardize => crate::textos::tr("z = (valor − media) / desviación muestral. Un valor de 2 está dos desviaciones por encima de la media. Se omiten los ausentes."),
            c::Arithmetic::Rank => crate::textos::tr("Ordena los valores válidos de menor a mayor y devuelve su posición desde 1. Los empates comparten la posición media. Se conserva el orden original."),
            c::Arithmetic::MovingAverage {..} => crate::textos::tr("Promedia la fila actual y las anteriores en el orden de la tabla. Si faltan filas o datos en la ventana, deja la celda vacía."),
            c::Arithmetic::Log => crate::textos::tr("Logaritmo natural. Usa valores positivos."),
            c::Arithmetic::Sqrt => crate::textos::tr("Raíz cuadrada. Usa valores mayores o iguales a cero."),
            c::Arithmetic::Square => crate::textos::tr("Multiplica cada valor por sí mismo."),
            _ => crate::textos::tr("Distancia de cada valor a cero."),
        });
    } else {
        ui.horizontal(|ui| {
            ui.label(tema::meta(t("inspector.calcular.con")));
            let es_numero = matches!(operando, Operando::Numero(_));
            if ui
                .selectable_label(es_numero, t("inspector.calcular.con.numero"))
                .clicked()
                && !es_numero
            {
                set_op(app, id, |op| {
                    if let Operacion::Calcular { operando, .. } = op {
                        *operando = Operando::Numero(1.0)
                    }
                });
            }
            if ui
                .selectable_label(!es_numero, t("inspector.calcular.con.columna"))
                .clicked()
                && es_numero
            {
                let otra = app
                    .doc
                    .columnas_entrada(id)
                    .into_iter()
                    .find(|c| *c != columna);
                if let Some(otra) = otra {
                    set_op(app, id, |op| {
                        if let Operacion::Calcular { operando, .. } = op {
                            *operando = Operando::Columna(otra)
                        }
                    });
                }
            }
        });
    }
    if !operador.is_model()
        && let Some(paso) = app.doc.paso(id)
    {
        formula(ui, &catalogo::expresion(&paso.visible(), &app.formato));
    }
    if !operador.is_model() {
        let mut extra = app
            .doc
            .paso(id)
            .unwrap()
            .conservar
            .clone()
            .unwrap_or_else(|| app.doc.columnas_entrada(id));
        ui.collapsing(crate::textos::tr("Incluir otras variables"), |ui| {
            for col in app.doc.columnas_entrada(id) {
                let mut on = extra.contains(&col);
                if ui.checkbox(&mut on, &col).changed() {
                    if on {
                        extra.push(col)
                    } else {
                        extra.retain(|v| v != &col)
                    }
                    app.editar(|d| d.paso_mut(id).unwrap().conservar = Some(extra.clone()));
                }
            }
        });
    }
    resultado_tabla(app, ui, id);
}

// ── Filtrar ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
enum TipoCondicion {
    Comparar(c::Comparison),
    Entre,
    Presente,
    Ausente,
}

fn filtrar(app: &mut App, ui: &mut Ui, id: &str, enfocar: bool) {
    let paso = app.doc.paso(id).unwrap();
    let mut condiciones = std::iter::once(paso.op.clone())
        .chain(paso.y.clone())
        .collect::<Vec<_>>();
    let mut grupo = None;
    let mut quitar = None;
    let total = condiciones.len();
    rotulo(ui, "inspector.filtrar.titulo");
    for (i, editado) in condiciones.iter_mut().enumerate() {
        let enfocar = enfocar && i == 0;
        ui.push_id((id, i), |ui| {
            if total > 1 {
                ui.horizontal(|ui| {
                    ui.strong(if i == 0 { crate::textos::tr("Si") } else { "Y" });
                    if ui
                        .small_button(crate::textos::tr("Quitar condición"))
                        .clicked()
                    {
                        quitar = Some(i)
                    }
                });
            }
            let actual = editado.clone();
            match &actual {
                Operacion::Categoria { columna, valor } => {
                    if let Some(nueva) = bloque_columna(app, ui, id, "columna", columna, enfocar) {
                        let op = app.doc.filtro(id, nueva);
                        *editado = op;
                    }
                    ui.label(crate::textos::tr("Conservar las filas con este valor"));
                    if let Some(labels) = app.doc.etiquetas_en(id, columna) {
                        let mut elegido = valor.clone();
                        egui::ComboBox::from_id_salt(("categoria", id))
                            .width(ui.available_width())
                            .truncate()
                            .selected_text(valor)
                            .show_ui(ui, |ui| {
                                for label in labels {
                                    ui.selectable_value(&mut elegido, label.clone(), label);
                                }
                            })
                            .response
                            .widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::ComboBox,
                                    true,
                                    crate::textos::tr("Valor de categoría"),
                                )
                            });
                        if elegido != *valor {
                            {
                                if let Operacion::Categoria { valor, .. } = editado {
                                    *valor = elegido;
                                }
                            }
                        }
                    }
                }
                Operacion::Filtrar { columna, condicion } => {
                    let columna = columna.clone();
                    let condicion = *condicion;
                    let grupo = &mut grupo;
                    let tipo = match condicion {
                        Condicion::Comparar(o, _) => TipoCondicion::Comparar(o),
                        Condicion::Entre(..) => TipoCondicion::Entre,
                        Condicion::Presente => TipoCondicion::Presente,
                        Condicion::Ausente => TipoCondicion::Ausente,
                    };
                    let mut opciones: Vec<(TipoCondicion, String, &str)> = c::COMPARISONS
                        .iter()
                        .map(|o| {
                            (
                                TipoCondicion::Comparar(*o),
                                catalogo::simbolo_comparacion(*o).to_owned(),
                                catalogo::nombre_comparacion(*o),
                            )
                        })
                        .collect();
                    opciones.push((
                        TipoCondicion::Entre,
                        "≤ ≤".into(),
                        t("condicion.entre.nombre"),
                    ));
                    opciones.push((
                        TipoCondicion::Presente,
                        "·".into(),
                        t("condicion.presente.nombre"),
                    ));
                    opciones.push((
                        TipoCondicion::Ausente,
                        "—".into(),
                        t("condicion.ausente.nombre"),
                    ));
                    ui.horizontal_wrapped(|ui| {
                        if let Some(c) = bloque_columna(app, ui, id, "columna", &columna, enfocar) {
                            if app.doc.etiquetas_en(id, &c).is_some() {
                                let nuevo = app.doc.filtro(id, c);
                                *editado = nuevo;
                            } else {
                                if let Operacion::Filtrar { columna, .. } = editado {
                                    *columna = c
                                }
                            }
                        }
                        if let Some(nuevo) = bloque_opcion(
                            app,
                            ui,
                            ("condicion", id),
                            t("inspector.filtrar.condicion"),
                            tipo,
                            &opciones,
                        ) {
                            // Conservar el número escrito al cambiar de comparación.
                            let base = match condicion {
                                Condicion::Comparar(_, n) | Condicion::Entre(n, _) => n,
                                _ => 0.0,
                            };
                            let nueva = match nuevo {
                                TipoCondicion::Comparar(o) => Condicion::Comparar(o, base),
                                TipoCondicion::Entre => Condicion::Entre(base, base + 10.0),
                                TipoCondicion::Presente => Condicion::Presente,
                                TipoCondicion::Ausente => Condicion::Ausente,
                            };
                            if let Operacion::Filtrar { condicion, .. } = editado {
                                *condicion = nueva
                            }
                        }
                        match condicion {
                            Condicion::Comparar(o, n) => {
                                if let Some((v, control)) = bloque_numero(
                                    app,
                                    ui,
                                    &format!("{id}/{i}"),
                                    "umbral",
                                    n,
                                    t("inspector.filtrar.umbral"),
                                ) {
                                    *grupo = Some(control);
                                    if let Operacion::Filtrar { condicion, .. } = editado {
                                        *condicion = Condicion::Comparar(o, v)
                                    }
                                }
                            }
                            Condicion::Entre(a, b) => {
                                if let Some((v, control)) = bloque_numero(
                                    app,
                                    ui,
                                    &format!("{id}/{i}"),
                                    "desde",
                                    a,
                                    t("inspector.filtrar.desde"),
                                ) {
                                    *grupo = Some(control);
                                    if let Operacion::Filtrar { condicion, .. } = editado {
                                        *condicion = Condicion::Entre(v, b)
                                    }
                                }
                                ui.label(tema::meta(t("inspector.filtrar.y")));
                                if let Some((v, control)) = bloque_numero(
                                    app,
                                    ui,
                                    &format!("{id}/{i}"),
                                    "hasta",
                                    b,
                                    t("inspector.filtrar.hasta"),
                                ) {
                                    *grupo = Some(control);
                                    if let Operacion::Filtrar { condicion, .. } = editado {
                                        *condicion = Condicion::Entre(a, v)
                                    }
                                }
                            }
                            Condicion::Presente | Condicion::Ausente => {}
                        }
                    });
                    if let Condicion::Entre(a, b) = condicion
                        && a > b
                    {
                        ui.colored_label(tema::aviso(), t("inspector.filtrar.entre_invertido"));
                    }
                    formula(
                        ui,
                        &catalogo::texto_condicion(&columna, condicion, &app.formato),
                    );
                    ui.label(tema::meta(match condicion {
                        Condicion::Ausente => {
                            crate::textos::tr("Se conservan únicamente las filas sin dato.")
                        }
                        Condicion::Presente => {
                            crate::textos::tr("Se conservan únicamente las filas con dato.")
                        }
                        _ => t("inspector.filtrar.ausentes"),
                    }));
                }
                _ => {}
            }
        });
    }
    if let Some(i) = quitar {
        condiciones.remove(i);
    }
    if ui.button(crate::textos::tr("+ Añadir condición")).clicked() {
        let cols = app.doc.columnas_entrada(id);
        if let Some(c) = cols
            .iter()
            .find(|c| {
                !condiciones
                    .iter()
                    .any(|op| op.columnas_usadas().contains(&c.as_str()))
            })
            .or(cols.first())
        {
            condiciones.push(app.doc.filtro(id, c.clone()));
        }
    }
    let paso = app.doc.paso(id).unwrap();
    if condiciones[0] != paso.op || condiciones[1..] != paso.y {
        app.editar_agrupado(grupo, |d| {
            if let Some(p) = d.paso_mut(id) {
                p.op = condiciones.remove(0);
                p.y = condiciones
            }
        });
    }
    let estado = app.estado(id);
    if let EstadoPaso::Vigente(c::Step::Filter {
        rows,
        excluded_false,
        excluded_missing,
        ..
    })
    | EstadoPaso::Obsoleto(c::Step::Filter {
        rows,
        excluded_false,
        excluded_missing,
        ..
    }) = &estado
    {
        let f = app.formato;
        let total = rows + excluded_false + excluded_missing;
        let obsoleto = matches!(estado, EstadoPaso::Obsoleto(_));
        tarjeta_resultado(ui, obsoleto, |ui| {
            ui.label(
                RichText::new(tf(
                    "inspector.filtrar.incluidas",
                    &[
                        ("n", &f.numero(*rows as f64)),
                        ("total", &f.numero(total as f64)),
                    ],
                ))
                .size(16.0)
                .color(tema::texto()),
            );
            barra_casos(ui, *rows, *excluded_false, *excluded_missing);
            egui::Grid::new(("casos", id))
                .num_columns(2)
                .spacing([10.0, 3.0])
                .show(ui, |ui| {
                    leyenda(
                        ui,
                        tema::acento(),
                        &tf(
                            "inspector.filtrar.cumplen",
                            &[("n", &f.numero(*rows as f64))],
                        ),
                    );
                    ui.end_row();
                    leyenda(
                        ui,
                        tema::texto_suave().gamma_multiply(0.45),
                        &tf(
                            "inspector.filtrar.no_cumplen",
                            &[
                                ("n", &f.numero(*excluded_false as f64)),
                                (
                                    "condicion",
                                    &match app.doc.paso(id) {
                                        Some(p) if p.y.is_empty() => match &p.op {
                                            Operacion::Filtrar { columna, condicion } => {
                                                catalogo::texto_no_cumple(columna, *condicion, &f)
                                            }
                                            _ => crate::textos::tr("otro valor").into(),
                                        },
                                        _ => crate::textos::tr("alguna condición no se cumple")
                                            .into(),
                                    },
                                ),
                            ],
                        ),
                    );
                    ui.end_row();
                    leyenda(
                        ui,
                        tema::aviso(),
                        &tf(
                            "inspector.filtrar.sin_dato",
                            &[("n", &f.numero(*excluded_missing as f64))],
                        ),
                    );
                    ui.end_row();
                });
            if !obsoleto
                && ui
                    .button(if app.ver_antes {
                        crate::textos::tr("Ver filas incluidas")
                    } else {
                        crate::textos::tr("Ver por qué se excluyeron")
                    })
                    .clicked()
            {
                app.ver_antes = !app.ver_antes;
                app.pagina = 0;
                app.tabla_desplegada = true;
                app.vista_estrecha = crate::app::VistaEstrecha::Lienzo;
            }
        });
    }
}

fn leyenda(ui: &mut Ui, color: egui::Color32, texto: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 3.0, color);
    ui.label(texto);
}

/// Barra proporcional de casos. Cada segmento lleva además texto en la leyenda.
fn barra_casos(ui: &mut Ui, incluidas: u64, falsas: u64, ausentes: u64) {
    let total = (incluidas + falsas + ausentes).max(1) as f32;
    let (r, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 10.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 5.0, tema::separador());
    let mut x = r.left();
    for (n, color) in [
        (incluidas, tema::acento()),
        (falsas, tema::texto_suave().gamma_multiply(0.45)),
        (ausentes, tema::aviso()),
    ] {
        let w = r.width() * n as f32 / total;
        let seg = egui::Rect::from_min_size(egui::pos2(x, r.top()), egui::vec2(w, r.height()));
        ui.painter().rect_filled(seg, 0.0, color);
        x += w;
    }
}

// ── Resumir ─────────────────────────────────────────────────────────────

fn resumir(app: &mut App, ui: &mut Ui, id: &str, enfocar: bool) {
    let Some(Operacion::Resumir { columna, medida }) = app.doc.paso(id).map(|p| p.op.clone())
    else {
        return;
    };
    let f = app.formato;
    rotulo(ui, "inspector.resumir.titulo");
    ui.horizontal_wrapped(|ui| {
        // Medida: cualquier resumen del catálogo.
        let mut elegida = medida.id();
        let r = egui::ComboBox::from_id_salt(("medida", id))
            .selected_text(catalogo::nombre_medida(medida, &f))
            .width(170.0)
            .show_ui(ui, |ui| {
                for spec in catalogo::biblioteca().filter(|s| Medida::desde_id(s.id).is_some()) {
                    ui.selectable_value(&mut elegida, spec.id, catalogo::nombre(spec.id));
                }
            });
        r.response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, t("inspector.resumir.medida"))
        });
        if r.response.has_focus() {
            app.selector_con_foco = true;
            let ids: Vec<&'static str> = catalogo::biblioteca()
                .filter(|s| s.category == c::Category::Summary)
                .map(|s| s.id)
                .collect();
            if let Some(v) = flechas(ui, r.response.id, &ids, &elegida) {
                elegida = v;
            }
        }
        if elegida != medida.id()
            && let Some(nueva) = Medida::desde_id(elegida)
        {
            set_op(app, id, |op| {
                if let Operacion::Resumir { medida, .. } = op {
                    *medida = nueva
                }
            });
        }
        ui.label(tema::meta(t("inspector.resumir.de")));
        if let Some(c) = bloque_columna(app, ui, id, "columna", &columna, enfocar) {
            set_op(app, id, |op| {
                if let Operacion::Resumir { columna, .. } = op {
                    *columna = c
                }
            });
        }
    });
    // Parámetros propios de la medida.
    match medida {
        Medida::Estadistico(c::Statistic::Percentile { percent }) => {
            ui.horizontal(|ui| {
                ui.label(tema::meta(t("inspector.resumir.percentil")));
                if let Some((v, control)) = bloque_numero(
                    app,
                    ui,
                    id,
                    "percentil",
                    percent,
                    t("inspector.resumir.percentil"),
                ) {
                    let v = v.clamp(0.0, 100.0);
                    set_op_agrupado(app, id, control, |op| {
                        if let Operacion::Resumir { medida, .. } = op {
                            *medida = Medida::Estadistico(c::Statistic::Percentile { percent: v })
                        }
                    });
                }
            });
            if !(0.0..=100.0).contains(&percent) {
                ui.colored_label(tema::error(), t("inspector.resumir.percentil.rango"));
            }
        }
        Medida::Estadistico(
            s @ (c::Statistic::Variance { population }
            | c::Statistic::StandardDeviation { population }),
        ) => {
            ui.horizontal(|ui| {
                let mut pob = population;
                ui.radio_value(&mut pob, false, t("inspector.resumir.muestral"));
                ui.radio_value(&mut pob, true, t("inspector.resumir.poblacional"));
                if pob != population {
                    let nueva = match s {
                        c::Statistic::Variance { .. } => c::Statistic::Variance { population: pob },
                        _ => c::Statistic::StandardDeviation { population: pob },
                    };
                    set_op(app, id, |op| {
                        if let Operacion::Resumir { medida, .. } = op {
                            *medida = Medida::Estadistico(nueva)
                        }
                    });
                }
            });
        }
        _ => {}
    }
    formula(ui, catalogo::campo(medida.id(), "formula"));
    resultado_resumen(app, ui, id, &columna);
}

/// Cifra grande, unidad, n y alcance. La sustitución completa vive en la
/// pestaña «Explicación».
fn resultado_resumen(app: &mut App, ui: &mut Ui, id: &str, columna: &str) {
    let estado = app.estado(id);
    let (step, obsoleto) = match &estado {
        EstadoPaso::Vigente(s) => (s.clone(), false),
        EstadoPaso::Obsoleto(s) => (s.clone(), true),
        _ => return,
    };
    let f = app.formato;
    let (cifra, n, missing) = match &step {
        c::Step::Mean {
            value, n, missing, ..
        } => (f.numero(*value), *n, *missing),
        c::Step::Summary {
            output, n, missing, ..
        } => (
            match output {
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
            },
            *n,
            *missing,
        ),
        _ => return,
    };
    let mut ver = false;
    tarjeta_resultado(ui, obsoleto, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(tema::cifra(&cifra).color(if obsoleto {
                tema::aviso()
            } else {
                tema::texto()
            }));
            ui.label(RichText::new(columna).size(16.0).color(tema::texto_suave()));
        });
        ui.label(tf(
            "inspector.resultado.n",
            &[
                ("n", &f.numero(n as f64)),
                ("ausentes", &f.numero(missing as f64)),
            ],
        ));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            iconos::en_linea(ui, Icono::Info, tema::acento());
            ui.label(
                tema::meta(tf(
                    "inspector.resultado.alcance",
                    &[("n", &f.numero(n as f64))],
                ))
                .color(tema::texto()),
            );
        });
        ui.add_space(2.0);
        ver = iconos::boton(ui, Icono::Ayuda, t("inspector.resultado.ver_explicacion")).clicked();
    });
    if ver {
        app.pestana = Pestana::Explicacion;
    }
}

fn tarjeta_resultado(ui: &mut Ui, obsoleto: bool, contenido: impl FnOnce(&mut Ui)) {
    ui.add_space(10.0);
    egui::Frame::new()
        .fill(if obsoleto {
            tema::aviso_fondo()
        } else {
            tema::panel_hundido()
        })
        .stroke(egui::Stroke::new(
            1.0,
            if obsoleto {
                tema::aviso()
            } else {
                tema::borde()
            },
        ))
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(tema::seccion(if obsoleto {
                t("inspector.resultado.obsoleto")
            } else {
                t("inspector.resultado")
            }));
            contenido(ui);
        });
}

fn resultado_tabla(app: &mut App, ui: &mut Ui, id: &str) {
    let estado = app.estado(id);
    let (step, obsoleto) = match &estado {
        EstadoPaso::Vigente(s) => (s, false),
        EstadoPaso::Obsoleto(s) => (s, true),
        _ => return,
    };
    let f = app.formato;
    tarjeta_resultado(ui, obsoleto, |ui| {
        if let Some(filas) = filas_paso(step) {
            ui.label(
                RichText::new(tf("dato.filas", &[("n", &f.numero(filas as f64))]))
                    .size(16.0)
                    .color(tema::texto()),
            );
        }
        if let c::Step::Model { report, .. } = step
            && !obsoleto
        {
            modelo(ui, report, &f);
        }
        if let c::Step::Derive { missing_output, .. } = step {
            if *missing_output > 0 {
                ui.horizontal(|ui| {
                    iconos::en_linea(ui, Icono::Aviso, tema::aviso());
                    ui.label(tf(
                        "inspector.calcular.ausentes",
                        &[("n", &f.numero(*missing_output as f64))],
                    ));
                });
            }
            ui.label(tema::meta(t("inspector.calcular.ver_tabla")));
        }
    });
}

fn avanzado(app: &mut App, ui: &mut Ui, id: &str, estado: &EstadoPaso) {
    egui::CollapsingHeader::new(t("inspector.avanzado"))
        .id_salt(("avanzado", id))
        .show(ui, |ui| {
            let es_resumen = app
                .doc
                .paso(id)
                .is_some_and(|p| matches!(p.op, Operacion::Resumir { .. }));
            egui::Grid::new(("avanzado_grid", id))
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    if es_resumen {
                        ui.label(t("inspector.avanzado.ausentes"));
                        ui.label(t("inspector.avanzado.ausentes.omitir"))
                            .on_hover_text(t("inspector.avanzado.ausentes.ayuda"));
                        ui.end_row();
                    }
                    ui.label(t("inspector.avanzado.decimales"));
                    let mut dec = app.formato.decimales;
                    if ui.add(egui::Slider::new(&mut dec, 0..=12)).changed() {
                        app.formato.decimales = dec;
                    }
                    ui.end_row();
                    ui.label(t("inspector.avanzado.separador"));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut app.formato.coma, true, t("inspector.avanzado.coma"));
                        ui.radio_value(&mut app.formato.coma, false, t("inspector.avanzado.punto"));
                    });
                    ui.end_row();
                    ui.label(t("inspector.avanzado.id"));
                    ui.label(tema::expresion(id))
                        .on_hover_text(t("inspector.id.ayuda"));
                    ui.end_row();
                    ui.label(t("inspector.avanzado.revision"));
                    ui.label(app.sesion.revision().to_string());
                    ui.end_row();
                    ui.label(t("inspector.avanzado.procedencia"));
                    let cadena: Vec<String> = app
                        .doc
                        .ancestros(id)
                        .iter()
                        .map(|a| nombre(app, a))
                        .collect();
                    ui.add(egui::Label::new(tema::meta(cadena.join(" > "))).wrap());
                    ui.end_row();
                    ui.label(t("inspector.avanzado.metodo"));
                    ui.label(tema::meta(t("inspector.avanzado.metodo.valor")));
                    ui.end_row();
                });
            ui.add_space(4.0);
            ui.label(tema::seccion(t("inspector.avanzado.diagnostico")));
            let diag = match estado {
                EstadoPaso::Vigente(s) | EstadoPaso::Obsoleto(s) => format!("{s:?}"),
                EstadoPaso::Error(f) => format!("{:?}", f.error),
                otro => t(otro.clave()).to_owned(),
            };
            ui.add(
                egui::Label::new(
                    RichText::new(diag)
                        .small()
                        .monospace()
                        .color(tema::texto_suave()),
                )
                .wrap(),
            );
        });
}

pub(crate) fn modelo(ui: &mut Ui, report: &c::ModelReport, f: &crate::formato::Formato) {
    if let (Some(a), Some(b)) = (report.intercept, report.slope) {
        ui.strong(if crate::textos::ingles() {
            format!(
                "Predicted Y = {} {} {} × X",
                f.numero(a),
                if b < 0.0 { "−" } else { "+" },
                f.numero(b.abs())
            )
        } else {
            format!(
                "Y estimada = {} {} {} × X",
                f.numero(a),
                if b < 0.0 { "−" } else { "+" },
                f.numero(b.abs())
            )
        });
    }
    ui.label(if crate::textos::ingles() {
        format!(
            "Training {} · Validation {} · Excluded {}",
            report.training, report.validation, report.excluded
        )
    } else {
        format!(
            "Entrenamiento {} · Validación {} · Excluidos {}",
            report.training, report.validation, report.excluded
        )
    });
    if let Some(m) = &report.multiclass {
        ui.strong(if crate::textos::ingles() {
            format!("Validation accuracy · {}%", f.numero(m.accuracy * 100.))
        } else {
            format!("Acierto en validación · {} %", f.numero(m.accuracy * 100.))
        });
        ui.label(if crate::textos::ingles() {
            format!("Log loss · {}", f.numero(m.log_loss))
        } else {
            format!("Pérdida logarítmica · {}", f.numero(m.log_loss))
        });
        ui.label(crate::textos::tr("Filas observadas · columnas predichas"));
        egui::ScrollArea::horizontal().show(ui, |ui| {
            egui::Grid::new("multinomial").striped(true).show(ui, |ui| {
                ui.strong("Real");
                for v in &m.labels {
                    ui.strong(v);
                }
                ui.end_row();
                for (name, row) in m.labels.iter().zip(&m.counts) {
                    ui.strong(name);
                    for value in row {
                        ui.monospace(value.to_string());
                    }
                    ui.end_row();
                }
            });
        });
        return;
    }
    if let Some(matrix) = report.confusion {
        ui.strong(crate::textos::tr("Matriz de confusión · validación"));
        egui::Grid::new("confusion").striped(true).show(ui, |ui| {
            ui.label("Real");
            ui.label("Pred. 0");
            ui.label("Pred. 1");
            ui.end_row();
            for (i, row) in matrix.iter().enumerate() {
                ui.strong(i.to_string());
                ui.label(row[0].to_string());
                ui.label(row[1].to_string());
                ui.end_row();
            }
        });
        egui::Grid::new("indicadores_clasificacion").show(ui, |ui| {
            for (nombre, valor) in crate::formato::clasificacion(matrix) {
                ui.label(nombre);
                ui.monospace(valor.map_or_else(
                    || crate::textos::tr("Sin casos").to_owned(),
                    |v| format!("{} %", f.numero(v)),
                ));
                ui.end_row();
            }
        });
        ui.collapsing(crate::textos::tr("Cómo leer las métricas"), |ui| {
            ui.label(crate::textos::tr("La diagonal cuenta aciertos. La exactitud los divide entre el total."));
            ui.label(crate::textos::tr("La precisión indica cuántos positivos predichos eran reales. La sensibilidad indica cuántos positivos reales se detectaron."));
            ui.label(crate::textos::tr("La especificidad indica qué porcentaje de negativos reales se identificó correctamente."));
            ui.label(crate::textos::tr("F1 combina precisión y sensibilidad mediante su media armónica. Baja cuando una de las dos es baja."));
            ui.label(crate::textos::tr("Sin casos indica que el denominador es cero."));
        });
    }
    if report.fit.is_none()
        && (report.multiple || report.confusion.is_some())
        && !report.coefficients.is_empty()
    {
        ui.collapsing(crate::textos::tr("Coeficientes"), |ui| {
            if report.confusion.is_some() {
                ui.label(crate::textos::tr(
                    "Escala de logaritmo de las probabilidades relativas (logit).",
                ));
            }
            if let Some(a) = report.intercept {
                ui.label(if crate::textos::ingles() {
                    format!("Constant {}", f.numero(a))
                } else {
                    format!("Constante  {}", f.numero(a))
                });
            }
            for (name, value) in &report.coefficients {
                ui.label(if crate::textos::ingles() {
                    format!("{name} {}", f.numero(*value))
                } else {
                    format!("{name}  {}", f.numero(*value))
                });
            }
        });
    }
    if let Some(r2) = report.r_squared {
        ui.label(if crate::textos::ingles() {
            format!("Validation R² {}", f.numero(r2))
        } else {
            format!("R² de validación  {}", f.numero(r2))
        });
    }
    ui.label(if crate::textos::ingles() {
        format!("Mean absolute error {}", f.numero(report.mae))
    } else {
        format!("Error absoluto medio  {}", f.numero(report.mae))
    });
    if report.history.len() > 1 {
        egui::CollapsingHeader::new(crate::textos::tr("Aprendizaje por época"))
            .id_salt(("learning", report.network.is_some()))
            .default_open(report.network.is_some())
            .show(ui, |ui| {
                let (area, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 80.0),
                    egui::Sense::hover(),
                );
                let peak = report
                    .history
                    .iter()
                    .map(|p| p[1])
                    .fold(f64::EPSILON, f64::max);
                let last = report.history.last().unwrap();
                let point = |p: [f64; 2]| {
                    egui::pos2(
                        area.left() + area.width() * (p[0] / last[0]) as f32,
                        area.bottom() - area.height() * (p[1] / peak) as f32,
                    )
                };
                for pair in report.history.windows(2) {
                    ui.painter().line_segment(
                        [point(pair[0]), point(pair[1])],
                        egui::Stroke::new(2.0, tema::acento()),
                    );
                }
                ui.label(if crate::textos::ingles() {
                    format!(
                        "Training RMSE from {} to {}",
                        f.numero(report.history[0][1]),
                        f.numero(last[1])
                    )
                } else {
                    format!(
                        "RMSE de entrenamiento desde {} hasta {}",
                        f.numero(report.history[0][1]),
                        f.numero(last[1])
                    )
                });
            });
    }
    ui.strong(if crate::textos::ingles() {
        format!("Validation RMSE {}", f.numero(report.rmse))
    } else {
        format!("RMSE de validación  {}", f.numero(report.rmse))
    });
    ui.label(if crate::textos::ingles(){format!("Using the training mean as the prediction gives an RMSE of {}. Lower values indicate a better fit.", f.numero(report.baseline_rmse))}else{format!("Prediciendo siempre la media del entrenamiento, el RMSE sería {}. Un error menor indica mejor ajuste en estas filas.", f.numero(report.baseline_rmse))});
    if report.network.is_some() {
        return;
    }
    let (area, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 150.0),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(area);
    let bounds = |axis: usize| {
        report
            .observations
            .iter()
            .chain(&report.curve)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), point| {
                (lo.min(point[axis]), hi.max(point[axis]))
            })
    };
    let (xmin, xmax) = bounds(0);
    let (ymin, ymax) = bounds(1);
    let norm = |v, lo, hi| {
        if lo == hi {
            0.5
        } else {
            ((v - lo) / (hi - lo)) as f32
        }
    };
    let plot = area.shrink2(egui::vec2(8.0, 12.0));
    let point = |&[x, y]: &[f64; 2]| {
        egui::pos2(
            plot.left() + plot.width() * norm(x, xmin, xmax),
            plot.bottom() - plot.height() * norm(y, ymin, ymax),
        )
    };
    for pair in report.curve.windows(2) {
        painter.line_segment(
            [point(&pair[0]), point(&pair[1])],
            egui::Stroke::new(2.0, tema::acento()),
        );
    }
    for p in &report.observations {
        painter.circle_filled(point(p), 3.0, tema::texto());
    }
    ui.label(tema::meta(if crate::textos::ingles() {
        format!(
            "X from {} to {} · Y from {} to {}",
            f.numero(xmin),
            f.numero(xmax),
            f.numero(ymin),
            f.numero(ymax)
        )
    } else {
        format!(
            "X de {} a {} · Y de {} a {}",
            f.numero(xmin),
            f.numero(xmax),
            f.numero(ymin),
            f.numero(ymax)
        )
    }));
    if report.multiple {
        ui.label(crate::textos::tr("Horizontal: predicción. Vertical: valor real. La diagonal representa un ajuste perfecto. Hasta 150 filas completas."));
        return;
    }
    ui.label(tema::meta(if crate::textos::ingles() {
        format!(
            "First {} observations and predicted values in blue.",
            report.observations.len()
        )
    } else {
        format!(
            "Puntos observados (primeros {}) y predicción en azul.",
            report.observations.len()
        )
    }));
}

fn arquitectura(ui: &mut Ui, widths: &[usize]) {
    let (area, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 128.0),
        egui::Sense::hover(),
    );
    let area = area.shrink(7.0);
    let point = |i: usize, j: usize| {
        egui::pos2(
            area.left() + area.width() * i as f32 / (widths.len() - 1) as f32,
            area.top() + area.height() * (j as f32 + 0.5) / widths[i] as f32,
        )
    };
    for i in 1..widths.len() {
        for j in 0..widths[i] {
            for k in 0..widths[i - 1] {
                ui.painter().line_segment(
                    [point(i - 1, k), point(i, j)],
                    egui::Stroke::new(0.6, tema::acento_medio()),
                );
            }
        }
    }
    for (i, &width) in widths.iter().enumerate() {
        for j in 0..width {
            ui.painter().circle_filled(
                point(i, j),
                3.3,
                if i == 0 {
                    tema::texto()
                } else {
                    tema::acento()
                },
            );
        }
    }
}

fn configurar_tabla(app: &mut App, ui: &mut Ui, id: &str, modo: c::Shape, actual: &[String]) {
    ui.label(catalogo::campo(modo.id(), "resumen"));
    let mut elegidas = actual.to_vec();
    let mut opciones = if modo == c::Shape::Assemble {
        app.doc
            .disponibles_para_montaje(app.doc.paso(id).unwrap().entrada.as_deref().unwrap())
    } else {
        app.doc.columnas_entrada(id)
    };
    if modo == c::Shape::Assemble {
        opciones.extend(app.doc.paso(id).unwrap().enlaces.keys().cloned());
    }
    if modo == c::Shape::Long {
        opciones.retain(|v| app.doc.etiquetas_en(id, v).is_none());
    }
    if modo == c::Shape::Assemble && !actual.is_empty() {
        for (i, col) in actual.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(i > 0, egui::Button::new(crate::textos::tr("Subir")))
                    .on_hover_text(crate::textos::tr("Mover a la izquierda"))
                    .clicked()
                {
                    elegidas.swap(i, i - 1);
                }
                if ui
                    .add_enabled(
                        i + 1 < actual.len(),
                        egui::Button::new(crate::textos::tr("Bajar")),
                    )
                    .on_hover_text(crate::textos::tr("Mover a la derecha"))
                    .clicked()
                {
                    elegidas.swap(i, i + 1);
                }
                ui.strong(col);
                if iconos::boton_icono(
                    ui,
                    Icono::Cruz,
                    &(if crate::textos::ingles() {
                        format!("Disconnect {col}")
                    } else {
                        format!("Desconectar {col}")
                    }),
                )
                .clicked()
                {
                    elegidas.retain(|v| v != col);
                }
            });
        }
        ui.separator();
    }
    if modo == c::Shape::Assemble {
        ui.collapsing(crate::textos::tr("Variables disponibles"), |ui| {
            for col in opciones.iter().filter(|v| !actual.contains(v)) {
                if iconos::boton(ui, Icono::Mas, col).clicked() {
                    elegidas.push(col.clone());
                }
            }
        });
    } else {
        for vieja in actual {
            if !opciones.contains(vieja) {
                opciones.push(vieja.clone());
            }
        }
        for col in opciones {
            let mut activa = elegidas.contains(&col);
            if ui
                .add_enabled(
                    !activa || elegidas.len() > 1,
                    egui::Checkbox::new(&mut activa, &col),
                )
                .changed()
            {
                if activa {
                    elegidas.push(col)
                } else {
                    elegidas.retain(|c| *c != col)
                }
            }
        }
    }
    if modo == c::Shape::Long {
        ui.label(crate::textos::tr("Código de variable en la tabla larga"));
        for (i, col) in elegidas.iter().enumerate() {
            ui.monospace(format!("{} = {col}", i + 1));
        }
    }
    if elegidas != actual {
        set_op(app, id, |op| {
            *op = Operacion::Tabla {
                modo,
                columnas: elegidas,
            }
        });
    }
    if matches!(modo, c::Shape::Select | c::Shape::Assemble) && !actual.is_empty() {
        ui.separator();
        let total = app.doc.numericas(id).len();
        ui.horizontal_wrapped(|ui| {
            for (key, titulo) in [
                ("mean", crate::textos::tr("Media")),
                ("standard_deviation", crate::textos::tr("Desviación típica")),
                ("covariance", crate::textos::tr("Covarianza")),
                ("pearson", "Pearson"),
                ("hypothesis", catalogo::nombre("hypothesis")),
                ("linear", crate::textos::tr("Regresión lineal")),
            ] {
                if ui
                    .add_enabled(
                        matches!(key, "linear" | "hypothesis")
                            || total >= 2
                            || total == 1 && matches!(key, "mean" | "standard_deviation"),
                        egui::Button::new(titulo),
                    )
                    .clicked()
                {
                    app.crear_paso(&crate::app::Destino::Despues(id.into()), key);
                    app.encuadrar = true;
                }
            }
        });
        if modo == c::Shape::Assemble && actual.len() <= 8 {
            return;
        }
        ui.label(crate::textos::tr(
            "Arrastra una variable a un puerto o añade una transformación.",
        ));
        for col in actual {
            ui.horizontal(|ui| {
                ui.dnd_drag_source(egui::Id::unique(("variable", id, col)), col.clone(), |ui| {
                    ui.strong(col)
                });
                if app.doc.etiquetas_en(id, col).is_some() {
                    if ui.button(crate::textos::tr("Filtrar")).clicked() {
                        let op = app.doc.filtro(id, col.clone());
                        let mut nuevo = None;
                        app.editar(|d| nuevo = d.agregar(id, op).ok());
                        app.seleccionar(nuevo);
                        app.encuadrar = true;
                    }
                } else if ui.button(crate::textos::tr("Transformar")).clicked() {
                    let mut nuevo = None;
                    app.editar(|d| {
                        let salida = d.nombre_libre(id, &format!("{col}_nuevo"));
                        nuevo = d.agregar(id, Operacion::calcular(col, 1., &salida)).ok();
                    });
                    app.seleccionar(nuevo);
                    app.encuadrar = true;
                }
            });
        }
    }
}

fn resumen_lineal(
    ui: &mut Ui,
    id: &str,
    objetivo: &str,
    r: &c::ModelReport,
    formato: &crate::formato::Formato,
) {
    let clave = egui::Id::unique(("resumen_lineal", id));
    let abrir = ui
        .button(crate::textos::tr("Resumen de regresión"))
        .clicked();
    if !abrir && !ui.data(|d| d.get_temp::<bool>(clave).unwrap_or_default()) {
        return;
    }
    let mut cerrar = false;
    let modal = egui::Modal::new(clave).show(ui.ctx(), |ui| {
        let size = ui.ctx().content_rect().size();
        ui.set_width((size.x - 64.).clamp(240., 740.));
        ui.heading(crate::textos::tr("Regresión lineal"));
        ui.label(if crate::textos::ingles() {
            format!("Outcome · {objetivo}")
        } else {
            format!("Variable predicha · {objetivo}")
        });
        ui.separator();
        egui::ScrollArea::both()
            .max_height((size.y - 190.).max(100.))
            .show(ui, |ui| {
                informe_lineal(ui, id, r, formato);
            });
        ui.separator();
        cerrar = ui.button(crate::textos::tr("Cerrar resumen")).clicked();
    });
    let visible = !cerrar && !modal.should_close();
    ui.data_mut(|d| d.insert_temp(clave, visible));
}

fn vaciar_modelo(app: &mut App, id: &str) {
    app.editar(|doc| {
        if let Some(p) = doc.paso_mut(id)
            && let Operacion::Calcular {
                columna,
                operando:
                    Operando::Modelo {
                        objetivo,
                        extras,
                        enlace,
                    },
                ..
            } = &mut p.op
        {
            p.entrada = None;
            columna.clear();
            objetivo.clear();
            extras.clear();
            *enlace = None;
            p.enlaces.clear();
            p.alias.clear();
        }
    });
}

pub fn nombre_conexion(app: &mut App, ctx: &egui::Context) {
    let Some((id, col, mut texto)) = app.renombrar.take() else {
        return;
    };
    let Some(p) = app.doc.paso(&id) else { return };
    let mut aplicar = false;
    let mut cerrar = false;
    let r = egui::Modal::new(Id::unique("nombre_conexion")).show(ctx, |ui| {
        ui.set_width(325.);
        ui.heading(crate::textos::tr("Nombre en este nodo"));
        ui.label(if crate::textos::ingles() {
            format!("Origin · {col}")
        } else {
            format!("Origen · {col}")
        });
        let campo = ui.text_edit_singleline(&mut texto);
        campo.request_focus();
        let nuevo = texto.trim();
        let valido = !nuevo.is_empty()
            && (nuevo == col
                || (!app.doc.columnas_entrada(&id).iter().any(|v| v == nuevo)
                    && !app
                        .doc
                        .columnas_salida(&id)
                        .iter()
                        .any(|v| v == nuevo && nuevo != p.nombre(&col))));
        if !valido {
            ui.label(crate::textos::tr("Escribe un nombre único."));
        }
        ui.horizontal(|ui| {
            aplicar = ui
                .add_enabled(
                    valido,
                    egui::Button::new(crate::textos::tr("Aplicar nombre")),
                )
                .clicked()
                || valido && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button(crate::textos::tr("Restaurar original")).clicked() {
                texto = col.clone();
                aplicar = true;
            }
            cerrar = ui.button(crate::textos::tr("Cancelar")).clicked();
        });
    });
    if aplicar {
        app.editar(|d| d.alias_local(&id, &col, texto.trim()))
    } else if !cerrar && !r.should_close() {
        app.renombrar = Some((id, col, texto));
    }
}

pub fn informe_lineal(
    ui: &mut Ui,
    id: &str,
    r: &c::ModelReport,
    formato: &crate::formato::Formato,
) {
    let f = crate::formato::Formato {
        decimales: 4,
        ..*formato
    };
    let p = |v: f64| {
        if v < 0.0001 {
            if f.coma {
                "< 0,0001".into()
            } else {
                "< 0.0001".into()
            }
        } else {
            f.numero(v)
        }
    };
    if let Some(fit) = &r.fit {
        ui.horizontal_wrapped(|ui| {
            ui.strong(if crate::textos::ingles() {
                format!("Model fit · n = {}", r.training)
            } else {
                format!("Ajuste · n = {}", r.training)
            });
            for (label, v) in [
                ("R²", fit.r2),
                (crate::textos::tr("R² ajustado"), fit.adjusted),
                (
                    crate::textos::tr("Error residual"),
                    Some(fit.residual_error),
                ),
            ] {
                ui.label(if crate::textos::ingles() {
                    format!("{label} {}", v.map_or("—".into(), |x| f.compacto(x)))
                } else {
                    format!("{label}   {}", v.map_or("—".into(), |x| f.compacto(x)))
                });
                ui.add_space(12.);
            }
        });
        if let Some((stat, prob)) = fit.f_test {
            let signo = if prob < 0.0001 { "" } else { "= " };
            ui.label(if crate::textos::ingles() {
                format!(
                    "F ({}, {}) = {} p {signo}{}",
                    r.coefficients.len(),
                    fit.df,
                    f.compacto(stat),
                    p(prob)
                )
            } else {
                format!(
                    "F({}, {}) = {}     p {signo}{}",
                    r.coefficients.len(),
                    fit.df,
                    f.compacto(stat),
                    p(prob)
                )
            });
        } else {
            ui.label(crate::textos::tr(
                "Sin variación suficiente para las pruebas F y t.",
            ));
        }
        ui.add_space(4.);
        egui::Grid::new(("coeficientes", id, ui.scope_id()))
            .striped(true)
            .spacing([18., 5.])
            .show(ui, |ui| {
                for h in [
                    crate::textos::tr("Término"),
                    crate::textos::tr("Coeficiente"),
                    crate::textos::tr("Error típ."),
                    "t",
                    crate::textos::tr("Valor p"),
                    "Sig.",
                    crate::textos::tr("IC 95 %"),
                ] {
                    ui.strong(h);
                }
                ui.end_row();
                let terms = std::iter::once((
                    crate::textos::tr("Constante"),
                    r.intercept.unwrap_or_default(),
                ))
                .chain(r.coefficients.iter().map(|(n, b)| (n.as_str(), *b)));
                for ((name, b), term) in terms.zip(&fit.terms) {
                    ui.label(name);
                    ui.monospace(f.compacto(b));
                    ui.monospace(f.compacto(term.se));
                    ui.monospace(term.test.map_or("—".into(), |(t, _)| f.compacto(t)));
                    ui.monospace(term.test.map_or("—".into(), |(_, prob)| p(prob)));
                    ui.colored_label(
                        tema::acento_hover(),
                        term.test.map_or("", |(_, p)| crate::copiar::stars(p)),
                    );
                    ui.monospace(format!(
                        "[{}  ·  {}]",
                        f.compacto(term.interval[0]),
                        f.compacto(term.interval[1])
                    ));
                    ui.end_row();
                }
            });
        ui.add_space(10.);
        ui.label(tema::meta(crate::copiar::legend()));
        ui.label(tema::meta(crate::textos::tr("Pruebas bilaterales e intervalos del 95 % con errores independientes, normales y de varianza constante.")));
    } else {
        ui.label(crate::textos::tr(
            "Faltan grados de libertad para estimar la incertidumbre.",
        ));
    }
    ui.separator();
    ui.strong(if crate::textos::ingles() {
        format!("Validation · {} observations", r.validation)
    } else {
        format!("Validación · {} observaciones", r.validation)
    });
    ui.label(if crate::textos::ingles() {
        format!(
            "R² {} RMSE {} Mean absolute error {}",
            r.r_squared.map_or("—".into(), |v| f.compacto(v)),
            f.compacto(r.rmse),
            f.compacto(r.mae)
        )
    } else {
        format!(
            "R²   {}      RMSE   {}      Error absoluto medio   {}",
            r.r_squared.map_or("—".into(), |v| f.compacto(v)),
            f.compacto(r.rmse),
            f.compacto(r.mae)
        )
    });
    ui.label(tema::meta(if crate::textos::ingles(){format!("Every fifth complete row is held out for validation. Rows excluded due to missing values · {}",r.excluded)}else{format!("Se reserva cada quinta fila completa para validar. Filas excluidas por datos ausentes · {}",r.excluded)}));
}
