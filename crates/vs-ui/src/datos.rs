//! Panel de datos: apertura de CSV, progreso, errores y columnas.

use crate::app::{App, caja_error};
use crate::iconos::{self, Icono};
use crate::sesion::Importacion;
use crate::tema;
use crate::textos::{t, tf};
use eframe::egui::{self, RichText, Ui};
use std::path::PathBuf;

pub fn panel(app: &mut App, ui: &mut Ui) {
    let inicio = app.doc.dataset.is_none();
    let leyendo = matches!(app.sesion.importacion, Importacion::EnCurso { .. });
    if inicio {
        if app.tiene_selector() {
            app.bienvenida(ui)
        } else {
            ui.heading("Tamiz");
        }
        ui.add_space(6.);
    }
    ui.add_enabled_ui(!leyendo, |ui| {
        if app.tiene_selector() {
            let abrir = if inicio {
                ui.add_sized(
                    [ui.available_width(), 42.],
                    egui::Button::new(
                        RichText::new(t("barra.abrir"))
                            .color(crate::tema::panel())
                            .strong(),
                    )
                    .fill(tema::acento())
                    .corner_radius(8),
                )
            } else {
                iconos::boton_primario(ui, Icono::Abrir, t("barra.abrir"), true)
            };
            if abrir.on_hover_text(t("barra.abrir.ayuda")).clicked() {
                app.examinar();
            }
            if inicio {
                ui.label(tema::meta(crate::textos::tr(
                    "O arrastra aquí un Excel, un CSV o un proyecto .tamiz.",
                )));
            }
        } else {
            ui.label(t("barra.abrir"));
            // Abrir archivo: siempre disponible por teclado.
            let campo = ui.add(
                egui::TextEdit::singleline(&mut app.ruta)
                    .hint_text(t("datos.ruta.pista"))
                    .desired_width(f32::INFINITY),
            );
            campo.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, t("datos.ruta.nombre"))
            });
            if app.enfocar_ruta {
                campo.request_focus();
                app.enfocar_ruta = false;
            }
            let intro = campo.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                let abrir = iconos::boton_con(
                    ui,
                    Icono::Abrir,
                    t("datos.abrir"),
                    !app.ruta.trim().is_empty(),
                    false,
                );
                if abrir.clicked() || (intro && !app.ruta.trim().is_empty()) {
                    let ruta = PathBuf::from(app.ruta.trim());
                    app.abrir_archivo(ruta);
                }
            });
        }
    });
    ui.add_space(6.);
    if !app.prep.queue.is_empty() {
        ui.horizontal(|ui| {
            ui.label(format!(
                "{} · {}",
                crate::preparar::tr("En cola", "Queued"),
                app.prep.queue.len()
            ));
            if matches!(app.sesion.importacion, Importacion::Error { .. })
                && ui
                    .button(crate::preparar::tr("Continuar", "Continue"))
                    .clicked()
            {
                app.sesion.descartar_importacion();
            }
            if ui
                .button(crate::preparar::tr("Vaciar cola", "Clear queue"))
                .clicked()
            {
                app.prep.queue.clear();
            }
        });
    }
    match app.sesion.importacion.clone() {
        Importacion::EnCurso { ruta, progreso } => {
            egui::Frame::new()
                .fill(tema::acento_suave())
                .corner_radius(6)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tf("datos.leyendo", &[("archivo", &nombre_archivo(&ruta))]));
                    });
                    let barra = match progreso {
                        Some(p) => egui::ProgressBar::new(p).show_percentage(),
                        None => egui::ProgressBar::new(0.0).animate(true),
                    };
                    ui.add(barra);
                    if iconos::boton(ui, Icono::Cancelar, t("accion.cancelar")).clicked() {
                        app.sesion.cancelar_importacion();
                    }
                });
        }
        Importacion::Error { fallo, .. } => {
            caja_error(app, ui, &fallo);
        }
        Importacion::Cancelada { ruta } => {
            ui.horizontal_wrapped(|ui| {
                iconos::en_linea(ui, Icono::Pausa, tema::texto_suave());
                ui.label(tf(
                    "datos.cancelada",
                    &[("archivo", &nombre_archivo(&ruta))],
                ));
                if iconos::boton(ui, Icono::Reintentar, t("accion.reintentar")).clicked() {
                    app.abrir_archivo(ruta.clone());
                }
            });
        }
        Importacion::Inactiva | Importacion::Revisar { .. } => {}
    }

    ui.add_space(6.0);
    ui.separator();
    let Some(dataset) = app.doc.dataset.clone() else {
        if leyendo {
            return;
        }
        if ui
            .button(if crate::textos::ingles() {
                "Generate data with AI"
            } else {
                "Generar datos con IA"
            })
            .clicked()
        {
            app.studio.start = true;
        }
        let selector = app.tiene_selector();
        let mut ejemplos = |ui: &mut Ui| {
            ui.add_space(6.);
            if ui
                .button(crate::textos::tr("¿Cómo cambia la media al filtrar?"))
                .clicked()
            {
                app.abrir_archivo(crate::ejemplo("scores.csv"));
                app.ejemplo_media = true;
            }
            ui.label(tema::meta(crate::textos::tr(
                "Ejemplo editable · 5 filas · 2 medias",
            )));
            ui.add_space(8.);
            let mut tablas = |ui: &mut Ui| {
                ui.vertical(|ui| {
                    for (archivo, titulo) in [
                        (
                            "aciertos.csv",
                            crate::textos::tr("Notas y valores ausentes"),
                        ),
                        ("modelos.csv", crate::textos::tr("Rectas y curvas")),
                        ("contrastes.tamiz", crate::catalogo::nombre("hypothesis")),
                        ("prediccion.csv", crate::textos::tr("Clasificación y redes")),
                    ] {
                        if ui.button(crate::textos::tr(titulo)).clicked() {
                            app.abrir_archivo(crate::ejemplo(archivo));
                        }
                    }
                });
            };
            tablas(ui);
        };
        if selector {
            ui.collapsing(
                if crate::textos::ingles() {
                    "Examples"
                } else {
                    "Ejemplos"
                },
                ejemplos,
            );
        } else {
            ejemplos(ui);
        }
        return;
    };
    ui.add_enabled_ui(!leyendo, |ui| crate::preparar::acciones(app, ui, &dataset));
    otras_tablas(app, ui);
    ui.label(RichText::new(&dataset.nombre).strong());
    ui.label(
        RichText::new(tf(
            "datos.resumen",
            &[
                ("filas", &app.formato.numero(dataset.filas as f64)),
                ("columnas", &dataset.columnas.len().to_string()),
            ],
        ))
        .color(tema::texto_suave()),
    );
    ui.add_space(6.0);
    ui.label(
        RichText::new(t("datos.columnas.ayuda"))
            .small()
            .color(tema::texto_suave()),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let campo = ui.add(
            egui::TextEdit::singleline(&mut app.buscar_columna)
                .hint_text(crate::textos::tr("Buscar columna"))
                .desired_width((ui.available_width() - 62.0).max(64.0)),
        );
        campo.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::TextInput,
                true,
                crate::textos::tr("Buscar columna"),
            )
        });
        if std::mem::take(&mut app.enfocar_busqueda) {
            campo.request_focus();
            campo.scroll_to_me(None);
        }
        if ui.small_button(crate::textos::tr("Limpiar")).clicked() {
            app.buscar_columna.clear();
            app.solo_ausentes = false;
            app.ordenar_ausentes = false;
        }
    });
    let con_ausentes = dataset
        .columnas
        .iter()
        .filter(|col| col.ausentes > 0)
        .count();
    ui.checkbox(
        &mut app.solo_ausentes,
        if crate::textos::ingles() {
            format!("With missing values ({con_ausentes})")
        } else {
            format!("Con ausentes ({con_ausentes})")
        },
    )
    .on_hover_text(crate::textos::tr(
        "Filtra la lista de columnas originales. Conserva todas las filas del análisis.",
    ));
    ui.checkbox(
        &mut app.ordenar_ausentes,
        crate::textos::tr("Más ausentes primero"),
    )
    .on_hover_text(crate::textos::tr(
        "Ordena solo esta lista. Los porcentajes se calculan sobre todas las filas originales.",
    ));
    let solo_ausentes = app.solo_ausentes;
    let consulta = crate::catalogo::normalizar(app.buscar_columna.trim());
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let mut columnas = dataset
                .columnas
                .iter()
                .filter(|col| !solo_ausentes || col.ausentes > 0)
                .filter(|col| {
                    consulta.is_empty()
                        || crate::catalogo::normalizar(&col.nombre).contains(&consulta)
                })
                .collect::<Vec<_>>();
            if app.ordenar_ausentes {
                columnas.sort_by_key(|col| std::cmp::Reverse(col.ausentes));
            }
            if columnas.is_empty() {
                ui.label(crate::textos::tr("Ninguna columna coincide."));
            }
            for col in columnas {
                let resaltada = app.columna_resaltada.as_deref() == Some(col.nombre.as_str());
                let marco = egui::Frame::new()
                    .fill(if resaltada {
                        tema::resalte()
                    } else {
                        tema::fondo()
                    })
                    .stroke(egui::Stroke::new(1.0, tema::borde()))
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(8, 6));
                let r = marco.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let id = egui::Id::unique(("columna", &col.nombre));
                        let arrastre = ui
                            .dnd_drag_source(id, col.nombre.clone(), |ui| {
                                ui.label(RichText::new(&col.nombre).strong());
                            })
                            .response;
                        arrastre.on_hover_text(t("datos.columna.arrastrar"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (icono, ayuda) = match col.tipo {
                                vs_contract::ColumnType::F64 => (
                                    Icono::Formula,
                                    tf("datos.columna.calcular", &[("columna", &col.nombre)]),
                                ),
                                _ => (
                                    Icono::Embudo,
                                    (if crate::textos::ingles() {
                                        format!("Filter by {}", col.nombre)
                                    } else {
                                        format!("Filtrar por {}", col.nombre)
                                    }),
                                ),
                            };
                            if iconos::boton_icono(ui, icono, &ayuda).clicked() {
                                app.calcular_desde_columna(&col.nombre);
                            }
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(match col.tipo {
                                vs_contract::ColumnType::F64 => t("tipo.numerica"),
                                _ => "categoría",
                            })
                            .small()
                            .color(tema::texto_suave()),
                        );
                        if col.ausentes > 0 {
                            iconos::en_linea(ui, Icono::Aviso, tema::aviso());
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} %",
                                    tf(
                                        "datos.ausentes",
                                        &[("n", &app.formato.numero(col.ausentes as f64))],
                                    ),
                                    crate::formato::Formato {
                                        decimales: 2,
                                        ..app.formato
                                    }
                                    .numero(100.0 * col.ausentes as f64 / dataset.filas as f64)
                                ))
                                .small()
                                .color(tema::aviso()),
                            );
                        } else {
                            ui.label(
                                RichText::new(t("datos.sin_ausentes"))
                                    .small()
                                    .color(tema::texto_suave()),
                            );
                        }
                    });
                });
                if r.response.interact(egui::Sense::click()).clicked() {
                    app.columna_resaltada = if resaltada {
                        None
                    } else {
                        Some(col.nombre.clone())
                    };
                }
                ui.add_space(4.0);
            }
        });
}

fn nombre_archivo(ruta: &std::path::Path) -> String {
    ruta.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| ruta.display().to_string())
}

pub struct TablaArrastrada(pub usize);

pub fn otras_tablas(app: &mut App, ui: &mut Ui) {
    if app.otros.is_empty() {
        return;
    }
    ui.label(tema::seccion(crate::textos::tr("Otras tablas")));
    ui.label(tema::meta(crate::textos::tr(
        "Arrastra al lienzo para cambiar de análisis. Cada tabla se guarda por separado.",
    )));
    let mut abrir = None;
    egui::ScrollArea::vertical()
        .id_salt("otras_tablas")
        .max_height(112.)
        .show(ui, |ui| {
            for (i, a) in app.otros.iter().enumerate() {
                if let Some(d) = &a.doc.dataset {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !app.guardando(),
                                egui::Button::new(crate::textos::tr("Abrir tabla")),
                            )
                            .clicked()
                        {
                            abrir = Some(i);
                        }
                        ui.dnd_drag_source(
                            egui::Id::unique(("tabla", &d.id)),
                            TablaArrastrada(i),
                            |ui| {
                                ui.add(
                                    egui::Label::new(format!(
                                        "{}{}",
                                        d.nombre,
                                        if a.pendiente { " *" } else { "" }
                                    ))
                                    .truncate(),
                                )
                                .on_hover_text(
                                    if crate::textos::ingles() {
                                        format!("{} · {} rows", d.nombre, d.filas)
                                    } else {
                                        format!("{} · {} filas", d.nombre, d.filas)
                                    },
                                );
                            },
                        );
                    });
                }
            }
        });
    if let Some(i) = abrir {
        app.activar_tabla(i);
    }
    ui.separator();
}
