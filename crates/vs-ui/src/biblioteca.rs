//! Biblioteca de operaciones. Un mismo listado sirve al panel lateral
//! «Operaciones» y a la paleta rápida que se abre desde el lienzo.
//!
//! Tres acciones distintas y nunca mezcladas:
//! - «¿Qué hace?» abre la ficha y no toca el análisis;
//! - «Añadir» inserta el paso en el destino indicado;
//! - Esc o «Cancelar» cierran sin cambios.
//!
//! Las operaciones que no caben en el destino se muestran igualmente, con el
//! motivo, para poder consultarlas.

use crate::app::{App, Destino};
use crate::catalogo::{self, CATEGORIAS};
use crate::iconos::{self, Icono};
use crate::tema;
use crate::textos::{t, tf};
use eframe::egui::{self, Id, Key, Modifiers, RichText, Sense, Ui};
use vs_contract as c;

#[derive(Debug, Clone)]
pub struct Paleta {
    pub destino: Destino,
    pub filtro: String,
    pub indice: usize,
    /// Posición en pantalla donde se abre. `None`: centrada en el lienzo.
    pub posicion: Option<egui::Pos2>,
    pub enfocar: bool,
}

impl Paleta {
    pub fn nueva(destino: Destino, posicion: Option<egui::Pos2>) -> Self {
        Self {
            destino,
            filtro: String::new(),
            indice: 0,
            posicion,
            enfocar: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Seccion {
    #[default]
    Basicas,
    Modelos,
    Contrastes,
}
/// Estado del panel lateral «Operaciones».
#[derive(Debug, Clone, Default)]
pub struct Panel {
    seccion: Seccion,
    pub filtro: String,
    /// Operación con foco o puntero encima (para F1).
    pub enfocada: Option<&'static str>,
    pub enfocar_busqueda: bool,
}

enum Accion {
    Anadir(&'static str),
    Ayuda(&'static str),
}

/// Destino natural de «Añadir»: después del paso seleccionado si produce
/// tabla; si es un resultado, en una rama desde su entrada; si no hay
/// selección, después de la tabla de datos.
pub fn destino_por_defecto(app: &App) -> Option<Destino> {
    let sel = app.sel.as_deref().and_then(|s| app.doc.paso(s));
    match sel {
        Some(p) if p.op.tipo().produce_tabla() => Some(Destino::Despues(p.id.clone())),
        Some(p) => p.entrada.clone().map(Destino::Despues),
        None => app.doc.fuente().map(|f| Destino::Despues(f.id.clone())),
    }
}

/// Motivo por el que `spec` no se puede añadir ahora. `None`: se puede.
pub fn impedimento(
    app: &App,
    spec: &c::OperationSpec,
    destino: Option<&Destino>,
) -> Option<&'static str> {
    if !spec.available {
        return Some(t("biblioteca.no_disponible"));
    }
    if app.doc.dataset.is_none() {
        return Some(t("biblioteca.sin_datos"));
    }
    let destino = destino?;
    if let Destino::Antes(_) = destino
        && spec.output != c::OutputKind::Table
    {
        return Some(t("biblioteca.solo_tabla_entre"));
    }
    let entrada = match destino {
        Destino::Despues(id) => Some(id.clone()),
        Destino::Antes(id) => app.doc.paso(id).and_then(|p| p.entrada.clone()),
    };
    if matches!(spec.id, "covariance" | "pearson")
        && entrada
            .as_ref()
            .is_some_and(|e| app.doc.numericas(e).len() < 2)
    {
        return Some(crate::textos::tr(
            "Selecciona al menos dos variables numéricas.",
        ));
    }
    if !matches!(
        spec.id,
        "hypothesis" | "filter" | "sort" | "complete" | "distinct" | "select" | "assemble"
    ) && entrada
        .as_ref()
        .is_some_and(|e| app.doc.numericas(e).is_empty())
    {
        return Some(t("biblioteca.sin_columnas"));
    }
    if spec.parameters.contains(&c::Parameter::NumericColumn)
        && entrada.is_some_and(|e| app.doc.columnas_salida(&e).is_empty())
    {
        return Some(t("biblioteca.sin_columnas"));
    }
    None
}

/// Texto «Se añadirá después de «…»» para orientar.
fn texto_destino(app: &App, destino: Option<&Destino>) -> String {
    match destino {
        Some(Destino::Despues(id)) | Some(Destino::Antes(id)) => {
            let nombre = app
                .doc
                .paso(id)
                .map(|p| catalogo::titulo_paso(&p.op, &app.formato))
                .unwrap_or_default();
            match destino {
                Some(Destino::Antes(_)) => tf("biblioteca.destino.antes", &[("paso", &nombre)]),
                _ => tf("biblioteca.destino.despues", &[("paso", &nombre)]),
            }
        }
        None => t("biblioteca.destino.ninguno").to_owned(),
    }
}

// ── Panel lateral ───────────────────────────────────────────────────────

pub fn panel(app: &mut App, ui: &mut Ui) {
    let destino = destino_por_defecto(app);
    let mut estado = std::mem::take(&mut app.biblioteca);
    estado.enfocada = None;
    let anterior = estado.seccion;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        for (tab, label) in [
            (
                Seccion::Basicas,
                if crate::textos::ingles() {
                    "Basic"
                } else {
                    "Básicas"
                },
            ),
            (Seccion::Modelos, crate::textos::tr("Modelos")),
            (
                Seccion::Contrastes,
                if crate::textos::ingles() {
                    "Tests"
                } else {
                    "Contrastes"
                },
            ),
        ] {
            ui.selectable_value(&mut estado.seccion, tab, label);
        }
    });
    if anterior != estado.seccion {
        estado.filtro.clear();
    }
    ui.add_space(6.0);
    let campo_id = Id::unique("biblioteca_busqueda");
    let campo = ui.add(
        egui::TextEdit::singleline(&mut estado.filtro)
            .id(campo_id)
            .hint_text(t("biblioteca.buscar.pista"))
            .desired_width(f32::INFINITY),
    );
    campo.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::SearchInput, true, t("biblioteca.buscar"))
    });
    if std::mem::take(&mut estado.enfocar_busqueda) {
        campo.request_focus();
    }
    ui.add_space(2.0);
    if estado.seccion == Seccion::Modelos {
        ui.label(tema::meta(crate::textos::tr(
            "Elige un modelo y conecta X e Y en el lienzo.",
        )));
    } else {
        ui.horizontal_wrapped(|ui| {
            iconos::en_linea(ui, Icono::Flecha, tema::texto_suave());
            ui.label(tema::meta(texto_destino(app, destino.as_ref())));
        });
    }
    ui.add_space(4.0);

    let mut accion = None;
    let mut contraste = None;
    egui::ScrollArea::vertical()
        .id_salt(("biblioteca_lista", estado.seccion))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut alguna = false;
            if estado.seccion == Seccion::Contrastes || !estado.filtro.is_empty() {
                let (total, numericas) = match &destino {
                    Some(Destino::Despues(id)) => (
                        app.doc.columnas_salida(id).len(),
                        app.doc.numericas(id).len(),
                    ),
                    _ => (0, 0),
                };
                for (grupo, metodos) in crate::contrastes::grupos() {
                    let mut primero = true;
                    for &k in metodos {
                        let nombre = crate::contrastes::nombre(k);
                        let (pregunta, ejemplo) = crate::contrastes::guia(k);
                        if !catalogo::coincide_texto(
                            &estado.filtro,
                            &format!(
                                "{} {grupo} {nombre} {pregunta} {ejemplo}",
                                catalogo::nombre("hypothesis")
                            ),
                        ) {
                            continue;
                        }
                        let color = crate::contrastes::color(k);
                        if primero {
                            ui.add_space(6.);
                            ui.label(tema::seccion(grupo).color(color));
                            primero = false;
                        }
                        alguna = true;
                        ui.push_id(nombre, |ui| {
                            egui::Frame::new()
                                .inner_margin(7)
                                .corner_radius(7)
                                .fill(tema::tinte(color))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    let disponible = total >= if k.single() { 1 } else { 2 }
                                        && (k.categorical()
                                            || numericas
                                                >= if k.single() || k.grouped() { 1 } else { 2 });
                                    let button = ui
                                        .horizontal(|ui| {
                                            iconos::en_linea(ui, Icono::Media, color);
                                            ui.add_enabled(
                                                disponible,
                                                egui::Button::new(
                                                    RichText::new(nombre).strong().color(color),
                                                )
                                                .frame(false)
                                                .wrap(),
                                            )
                                        })
                                        .inner
                                        .on_disabled_hover_text(if crate::textos::ingles() {
                                            "Check input columns"
                                        } else {
                                            "Revisa las columnas de entrada"
                                        });
                                    if button.clicked() {
                                        accion = Some(Accion::Anadir("hypothesis"));
                                        contraste = Some(k);
                                    }
                                    ui.label(tema::meta(pregunta));
                                    ui.collapsing(
                                        if crate::textos::ingles() {
                                            "Example"
                                        } else {
                                            "Ejemplo"
                                        },
                                        |ui| {
                                            ui.label(ejemplo);
                                            ui.label(tema::meta(crate::contrastes::help(k)));
                                        },
                                    );
                                });
                        });
                    }
                }
            }
            if estado.seccion == Seccion::Basicas || !estado.filtro.is_empty() {
                for (id, nombre, ayuda) in [
                    (
                        "standardize",
                        crate::textos::tr("Estandarizar"),
                        crate::textos::tr("Puntuación z con desviación muestral"),
                    ),
                    (
                        "rank",
                        crate::textos::tr("Asignar rangos"),
                        crate::textos::tr("Posiciones con empates promediados"),
                    ),
                    (
                        "moving_average",
                        crate::textos::tr("Media móvil"),
                        crate::textos::tr("Suavizar una serie por ventanas"),
                    ),
                ] {
                    if !catalogo::coincide_texto(
                        &estado.filtro,
                        &(if crate::textos::ingles() {
                            format!("{nombre} {ayuda} transform")
                        } else {
                            format!("{nombre} {ayuda} transformar")
                        }),
                    ) {
                        continue;
                    }
                    if !alguna {
                        ui.label(tema::seccion(crate::textos::tr("Preparar datos")));
                    }
                    alguna = true;
                    if ui
                        .add_enabled(destino.is_some(), egui::Button::new(format!("+ {nombre}")))
                        .on_hover_text(ayuda)
                        .clicked()
                    {
                        accion = Some(Accion::Anadir(id));
                    }
                }

                for cat in CATEGORIAS {
                    let ops: Vec<_> = catalogo::biblioteca()
                        .filter(|s| {
                            s.id != "hypothesis"
                                && s.category == cat
                                && catalogo::coincide(&estado.filtro, s.id)
                        })
                        .collect();
                    if ops.is_empty() {
                        continue;
                    }
                    alguna = true;
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                        ui.painter()
                            .circle_filled(r.center(), 3.5, tema::color_categoria(cat));
                        ui.label(tema::seccion(t(catalogo::clave_categoria(cat))));
                    })
                    .response
                    .on_hover_text(t(catalogo::clave_categoria_ayuda(cat)));
                    for spec in ops {
                        let motivo = impedimento(app, spec, destino.as_ref());
                        let (a, enfocada) = fila_panel(ui, spec, motivo);
                        if enfocada {
                            estado.enfocada = Some(spec.id);
                        }
                        if a.is_some() {
                            accion = a;
                        }
                    }
                }
            }
            if estado.seccion == Seccion::Modelos || !estado.filtro.is_empty() {
                let mut grupo = "";
                for (id, op, ayuda) in modelos(&estado.filtro) {
                    let (familia, color, _) = estilo_modelo(op);
                    if grupo != familia {
                        ui.add_space(10.);
                        ui.label(tema::seccion(familia).color(color));
                        grupo = familia;
                    }
                    alguna = true;
                    if ficha_modelo(ui, id, op, ayuda, false).clicked() && destino.is_some() {
                        accion = Some(Accion::Anadir(id));
                    }
                    ui.add_space(4.);
                }
            }
            if !alguna {
                ui.add_space(12.0);
                ui.label(RichText::new(t("biblioteca.sin_resultados")).color(tema::texto_suave()));
            }
        });
    app.biblioteca = estado;
    match accion {
        Some(Accion::Anadir(id)) => {
            if let Some(d) = destino {
                app.crear_configurado(&d, id, contraste);
            }
        }
        Some(Accion::Ayuda(id)) => {
            let foco = ui.memory(|m| m.focused());
            app.abrir_ficha(id, foco);
        }
        None => {}
    }
}

/// Fila del panel. Devuelve la acción elegida y si tiene foco o puntero.
fn fila_panel(
    ui: &mut Ui,
    spec: &'static c::OperationSpec,
    motivo: Option<&'static str>,
) -> (Option<Accion>, bool) {
    let nombre = catalogo::nombre(spec.id);
    let mut accion = None;
    let mut enfocada = false;
    let marco = egui::Frame::new()
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(8, 7));
    let r = marco.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            icono_operacion(ui, spec, 30.0, motivo.is_none());
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 72.0).max(60.0));
                ui.label(RichText::new(nombre).size(14.5).color(if motivo.is_none() {
                    tema::texto()
                } else {
                    tema::texto_suave()
                }));
                ui.label(tema::meta(catalogo::campo(spec.id, "resumen")));
                if let Some(m) = motivo {
                    ui.horizontal_wrapped(|ui| {
                        iconos::en_linea(ui, Icono::Info, tema::texto_suave());
                        ui.label(tema::meta(m).italics());
                    });
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                let anadir = ui
                    .add_enabled_ui(motivo.is_none(), |ui| {
                        iconos::boton_icono(
                            ui,
                            Icono::Mas,
                            &tf("biblioteca.anadir", &[("op", nombre)]),
                        )
                    })
                    .inner;
                if anadir.clicked() {
                    accion = Some(Accion::Anadir(spec.id));
                }
                let ayuda = iconos::boton_icono(
                    ui,
                    Icono::Ayuda,
                    &tf("biblioteca.que_hace", &[("op", nombre)]),
                );
                if ayuda.clicked() {
                    accion = Some(Accion::Ayuda(spec.id));
                }
                enfocada |= anadir.has_focus() || ayuda.has_focus();
            });
        });
    });
    let fondo = r.response.interact(Sense::hover());
    enfocada |= fondo.hovered();
    if enfocada {
        ui.painter().rect_filled(
            r.response.rect,
            8.0,
            tema::acento_suave().gamma_multiply(0.55),
        );
    }
    // Nombre accesible del conjunto: nombre y resumen.
    fondo.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::ListItem,
            true,
            format!("{nombre}: {}", catalogo::campo(spec.id, "resumen")),
        )
    });
    (accion, enfocada)
}

/// Cuadro con el icono de la operación teñido con su categoría.
pub fn icono_operacion(ui: &mut Ui, spec: &c::OperationSpec, lado: f32, activo: bool) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(lado, lado), Sense::hover());
    let color = if activo {
        tema::color_operacion(spec.id, spec.category)
    } else {
        tema::tenue()
    };
    ui.painter().rect_filled(r, lado * 0.26, tema::tinte(color));
    iconos::pintar(
        ui.painter(),
        r.shrink(lado * 0.2),
        tema::icono_operacion(spec.id),
        color,
    );
}

// ── Paleta rápida ───────────────────────────────────────────────────────

const ANCHO_PALETA: f32 = 380.0;

pub fn mostrar_paleta(app: &mut App, ctx: &egui::Context) {
    let Some(mut estado) = app.paleta.clone() else {
        return;
    };
    let candidatas: Vec<(&'static c::OperationSpec, Option<&'static str>)> = CATEGORIAS
        .iter()
        .flat_map(|cat| catalogo::biblioteca().filter(move |s| s.category == *cat))
        .filter(|s| catalogo::coincide(&estado.filtro, s.id))
        .map(|s| (s, impedimento(app, s, Some(&estado.destino))))
        .collect();
    let modelos: Vec<_> = modelos(&estado.filtro).collect();
    let total = candidatas.len() + modelos.len();
    if estado.indice >= total {
        estado.indice = total.saturating_sub(1);
    }
    let mut accion = None;
    let mut cerrar = false;
    // Con la ficha abierta, Esc la cierra primero (lo gestiona la app).
    let ficha_abierta = app.ficha.is_some();

    // Teclado antes de dibujar, para que la caja de texto no consuma flechas.
    let mut desplazar = false;
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::ArrowDown) && total > 0 {
            estado.indice = (estado.indice + 1) % total;
            desplazar = true;
        }
        if i.consume_key(Modifiers::NONE, Key::ArrowUp) && total > 0 {
            estado.indice = (estado.indice + total - 1) % total;
            desplazar = true;
        }
        if i.consume_key(Modifiers::NONE, Key::Enter) {
            if let Some((s, None)) = candidatas.get(estado.indice) {
                accion = Some(Accion::Anadir(s.id))
            } else if estado.indice >= candidatas.len()
                && let Some(m) = modelos.get(estado.indice - candidatas.len())
            {
                accion = Some(Accion::Anadir(m.0))
            }
        }
        if i.consume_key(Modifiers::NONE, Key::F1)
            && let Some((s, _)) = candidatas.get(estado.indice)
        {
            accion = Some(Accion::Ayuda(s.id));
        }
        if !ficha_abierta && i.consume_key(Modifiers::NONE, Key::Escape) {
            cerrar = true;
        }
    });

    let recien_abierta = estado.enfocar;
    let titulo = match &estado.destino {
        Destino::Despues(_) => t("paleta.titulo"),
        Destino::Antes(_) => t("paleta.titulo.insertar"),
    };
    // Posición estable: se ajusta a la pantalla con un tamaño máximo fijo,
    // no con el del contenido (que cambia al filtrar y la haría saltar).
    let pantalla = ctx.content_rect();
    // Cabecera, buscador y pie ocupan unos 170 pt: la lista usa el resto,
    // también en ventanas bajas (480×300 pt a escala 200 %).
    let alto_max = (pantalla.height() - 190.0).clamp(64.0, 430.0);
    let ancho = ANCHO_PALETA.min(pantalla.width() - 44.0);
    let (ancho_total, alto_total) = (ancho + 28.0, alto_max + 160.0);
    let mut area = egui::Area::new(Id::unique("paleta"))
        .order(egui::Order::Foreground)
        .constrain(false);
    area = match estado.posicion {
        Some(p) => area.fixed_pos(egui::pos2(
            p.x.min(pantalla.right() - ancho_total - 8.0)
                .max(pantalla.left() + 8.0),
            p.y.min(pantalla.bottom() - alto_total - 8.0)
                .max(pantalla.top() + 8.0),
        )),
        None => area.anchor(
            egui::Align2::CENTER_TOP,
            egui::vec2(
                0.0,
                ((pantalla.height() - alto_total) / 2.0).clamp(4.0, 80.0),
            ),
        ),
    };
    let destino_txt = texto_destino(app, Some(&estado.destino));
    let respuesta = area.show(ctx, |ui| {
        egui::Frame::popup(ui.style())
            .inner_margin(12)
            .corner_radius(10)
            .show(ui, |ui| {
                // La fila entera es el objetivo del clic: textos no seleccionables.
                ui.style_mut().interaction.selectable_labels = false;
                ui.set_width(ancho);
                ui.label(tema::titulo(titulo));
                ui.label(tema::meta(destino_txt));
                ui.add_space(4.0);
                let campo_id = Id::unique("paleta_busqueda");
                let campo = ui.add(
                    egui::TextEdit::singleline(&mut estado.filtro)
                        .id(campo_id)
                        .hint_text(t("biblioteca.buscar.pista"))
                        .desired_width(f32::INFINITY),
                );
                campo.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::TextInput, true, t("paleta.buscar"))
                });
                if estado.enfocar {
                    campo.request_focus();
                    estado.enfocar = false;
                }
                if campo.changed() {
                    estado.indice = 0;
                }
                ui.add_space(4.0);
                if total == 0 {
                    ui.label(
                        RichText::new(t("biblioteca.sin_resultados")).color(tema::texto_suave()),
                    );
                }
                egui::ScrollArea::vertical()
                    .id_salt("paleta_lista")
                    .max_height(alto_max)
                    .show(ui, |ui| {
                        let mut categoria = None;
                        for (i, (spec, motivo)) in candidatas.iter().enumerate() {
                            if categoria != Some(spec.category) {
                                categoria = Some(spec.category);
                                ui.add_space(4.0);
                                ui.label(tema::seccion(t(catalogo::clave_categoria(
                                    spec.category,
                                ))));
                            }
                            let activa = i == estado.indice;
                            let (a, encima) =
                                fila_paleta(ui, spec, *motivo, activa, activa && desplazar);
                            if encima {
                                estado.indice = i;
                            }
                            if a.is_some() {
                                accion = a;
                            }
                        }
                        let mut grupo = "";
                        for (j, &(id, op, ayuda)) in modelos.iter().enumerate() {
                            let (familia, color, _) = estilo_modelo(op);
                            if grupo != familia {
                                ui.label(tema::seccion(familia).color(color));
                                grupo = familia;
                            }
                            let i = candidatas.len() + j;
                            let fila = ficha_modelo(ui, id, op, ayuda, i == estado.indice);
                            if fila.clicked() {
                                accion = Some(Accion::Anadir(id))
                            }
                            if fila.hovered() && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO)
                            {
                                estado.indice = i
                            }
                            if desplazar && i == estado.indice {
                                fila.scroll_to_me(None);
                            }
                        }
                    });
                ui.add_space(4.0);
                ui.label(tema::meta(t("paleta.teclas")));
            });
    });
    if respuesta.response.clicked_elsewhere() && !recien_abierta && !ficha_abierta {
        cerrar = true;
    }
    match accion {
        Some(Accion::Anadir(id)) => {
            app.paleta = None;
            app.crear_paso(&estado.destino, id);
        }
        Some(Accion::Ayuda(id)) => {
            app.paleta = Some(estado);
            app.abrir_ficha(id, Some(Id::unique("paleta_busqueda")));
        }
        None if cerrar => app.paleta = None,
        None => app.paleta = Some(estado),
    }
}

fn fila_paleta(
    ui: &mut Ui,
    spec: &'static c::OperationSpec,
    motivo: Option<&'static str>,
    activa: bool,
    desplazar: bool,
) -> (Option<Accion>, bool) {
    let nombre = catalogo::nombre(spec.id);
    let mut accion = None;
    let marco = egui::Frame::new()
        .fill(if activa {
            tema::acento_suave()
        } else {
            egui::Color32::TRANSPARENT
        })
        .corner_radius(7)
        .inner_margin(egui::Margin::symmetric(8, 6));
    let mut ayuda_clic = false;
    let r = marco.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            icono_operacion(ui, spec, 26.0, motivo.is_none());
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 36.0).max(60.0));
                ui.label(RichText::new(nombre).color(if motivo.is_none() {
                    tema::texto()
                } else {
                    tema::texto_suave()
                }));
                ui.label(tema::meta(
                    motivo.unwrap_or(catalogo::campo(spec.id, "resumen")),
                ));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ayuda_clic = iconos::boton_icono(
                    ui,
                    Icono::Ayuda,
                    &tf("biblioteca.que_hace", &[("op", nombre)]),
                )
                .clicked();
            });
        });
    });
    // La fila entera añade (si cabe); la ayuda es un botón aparte.
    let fila = r.response.interact(if motivo.is_none() {
        Sense::click()
    } else {
        Sense::hover()
    });
    fila.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, motivo.is_none(), activa, nombre)
    });
    if desplazar {
        fila.scroll_to_me(Some(egui::Align::Center));
    }
    if ayuda_clic {
        accion = Some(Accion::Ayuda(spec.id));
    } else if fila.clicked() {
        accion = Some(Accion::Anadir(spec.id));
    }
    (accion, fila.hovered())
}
fn estilo_modelo(op: Option<c::Arithmetic>) -> (&'static str, egui::Color32, Icono) {
    op.map(catalogo::familia).unwrap_or_else(|| {
        (
            crate::supervivencia::family(),
            crate::supervivencia::color(),
            Icono::Media,
        )
    })
}
fn modelos(
    filtro: &str,
) -> impl Iterator<Item = (&'static str, Option<c::Arithmetic>, &'static str)> + '_ {
    use crate::supervivencia as sv;
    ["km", "logrank", "cox"]
        .into_iter()
        .map(|id| (id, None, sv::help(id)))
        .chain(
            catalogo::MODELOS
                .iter()
                .map(|&(id, op, ayuda)| (id, Some(op), crate::textos::tr(ayuda))),
        )
        .filter(move |&(id, op, ayuda)| {
            let nombre = op
                .map(catalogo::nombre_aritmetica)
                .unwrap_or_else(|| sv::title(id));
            let familia = estilo_modelo(op).0;
            catalogo::coincide_texto(
                filtro,
                &format!(
                    "{nombre} {familia} {ayuda} {id} modelo model {}",
                    if op.is_some() {
                        "prediction predicción"
                    } else {
                        "survival"
                    }
                ),
            )
        })
}
fn ficha_modelo(
    ui: &mut Ui,
    id: &str,
    op: Option<c::Arithmetic>,
    ayuda: &str,
    activo: bool,
) -> egui::Response {
    let nombre = op
        .map(catalogo::nombre_aritmetica)
        .unwrap_or_else(|| crate::supervivencia::title(id));
    let (_, color, icono) = estilo_modelo(op);
    ficha_generica(ui, nombre, ayuda, activo, color, icono)
}
fn ficha_generica(
    ui: &mut Ui,
    nombre: &str,
    ayuda: &str,
    activo: bool,
    color: egui::Color32,
    icono: Icono,
) -> egui::Response {
    let fila = egui::Frame::new()
        .inner_margin(8)
        .corner_radius(8)
        .stroke(egui::Stroke::new(
            1.,
            if activo {
                color
            } else {
                egui::Color32::TRANSPARENT
            },
        ))
        .fill(tema::tinte(color))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(23., 23.), Sense::hover());
                iconos::pintar(ui.painter(), r.shrink(2.), icono, color);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 26.).max(60.));
                    ui.label(RichText::new(nombre).strong().color(color));
                    ui.label(tema::meta(ayuda));
                });
                iconos::en_linea(ui, Icono::Mas, color);
            });
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    fila.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("+ {nombre}")));
    fila
}
