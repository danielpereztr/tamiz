//! Lienzo de análisis y su lista equivalente. Ambos muestran el mismo
//! documento; la lista es la alternativa accesible y de teclado.
//!
//! Dos estructuras de nodo:
//! - transformación (tabla → tabla): barra de categoría, título,
//!   expresión y una línea de metadatos;
//! - resultado (tabla → cifra): cifra grande, unidad, n y la condición de
//!   la rama de la que procede.
//!
//! Sin franja de estado en cada tarjeta: un resultado vigente no lleva
//! etiqueta; solo se avisa (insignia con icono y palabra) cuando calcula,
//! está desactualizado o falla.

use crate::app::{App, Destino, Lateral, ModoLienzo, VistaEstrecha};
use crate::biblioteca::{self, Paleta};
use crate::catalogo;
use crate::documento::{Disposicion, Operacion, Operando, PasoId};
use crate::iconos::{self, Icono};
use crate::sesion::EstadoPaso;
use crate::tema;
use crate::textos::{t, tf};
use eframe::egui::{
    self, Color32, CornerRadius, Id, Pos2, Rect, RichText, Role, Sense, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo, epaint::CubicBezierShape, pos2, vec2,
};
use std::collections::BTreeSet;
use vs_contract as c;

const ALTO: f32 = 92.0;
const ALTO_RESULTADO: f32 = 128.0;
const PUERTO: f32 = 9.0;

/// Altura de la tarjeta según su estructura.
const FILA: f32 = 26.;
const X: Color32 = Color32::from_rgb(27, 98, 173);
const Y: Color32 = Color32::from_rgb(160, 63, 119);
fn base(op: &Operacion) -> f32 {
    if matches!(
        op,
        Operacion::Tabla {
            modo: c::Shape::Select | c::Shape::Assemble,
            ..
        }
    ) {
        70.
    } else if op.tipo().produce_tabla() {
        ALTO
    } else {
        ALTO_RESULTADO
    }
}
const VISIBLES: usize = 8;
fn plegable(paso: &crate::documento::Paso) -> Option<usize> {
    if let Operacion::Tabla {
        modo: c::Shape::Select | c::Shape::Assemble,
        columnas,
    } = &paso.op
        && columnas.len() > VISIBLES
    {
        Some(columnas.len())
    } else {
        None
    }
}
// Keep connections to folded variables anchored on the expansion row.
fn indice_salida(paso: &crate::documento::Paso, nombre: &str) -> Option<usize> {
    if let Some(i) = salidas(paso).position(|v| paso.nombre(v) == nombre) {
        return Some(i);
    }
    if !paso.expandido
        && let Operacion::Tabla { columnas, .. } = &paso.op
        && columnas
            .iter()
            .skip(VISIBLES)
            .any(|v| paso.nombre(v) == nombre)
    {
        return Some(VISIBLES + usize::from(montaje(&paso.op)));
    }
    None
}
fn salidas(paso: &crate::documento::Paso) -> impl Iterator<Item = &String> {
    let (cols, calculo) = match &paso.op {
        Operacion::Tabla {
            modo: c::Shape::Select | c::Shape::Assemble,
            columnas,
        } => (
            if paso.expandido {
                columnas.as_slice()
            } else {
                &columnas[..columnas.len().min(VISIBLES)]
            },
            None,
        ),
        Operacion::Calcular {
            nombre, operador, ..
        } => {
            let cols = if operador.is_model() {
                &[][..]
            } else {
                paso.conservar.as_deref().unwrap_or_default()
            };
            (cols, Some(nombre))
        }
        _ => (&[][..], None),
    };
    cols.iter().chain(calculo)
}
fn entradas(op: &Operacion) -> Vec<(&'static str, &str, Color32)> {
    match op {
        Operacion::Calcular {
            columna,
            operando: Operando::Modelo { objetivo, .. },
            ..
        } => {
            vec![
                (crate::textos::tr("X · Predictoras"), columna, tema::tono(X)),
                (crate::textos::tr("Y · Predicha"), objetivo, tema::tono(Y)),
            ]
        }
        Operacion::Supervivencia(q) => {
            let mut v = vec![
                (crate::supervivencia::time(), q.time.as_str(), tema::tono(X)),
                (
                    crate::supervivencia::event(),
                    q.event.as_str(),
                    tema::tono(Y),
                ),
            ];
            match &q.method {
                c::SurvivalMethod::LogRank(g) => {
                    v.push((crate::textos::tr("Grupo"), g, crate::supervivencia::color()))
                }
                c::SurvivalMethod::Cox(xs) => {
                    for x in xs {
                        v.push(("X", x, tema::tono(X)))
                    }
                    if xs.len() < 12 {
                        v.push(("+ X", "", tema::tono(X)))
                    }
                }
                _ => {}
            }
            v
        }
        Operacion::Contraste(q) => {
            let mut v = vec![("X", q.x.as_str(), tema::tono(X))];
            if !q.kind.single() {
                v.push((
                    if q.kind.grouped() {
                        crate::textos::tr("Grupo")
                    } else {
                        "Y"
                    },
                    &q.y,
                    tema::tono(Y),
                ))
            }
            v
        }
        Operacion::Par { x, y, .. } => vec![("X", x, tema::tono(X)), ("Y", y, tema::tono(Y))],
        Operacion::Resumir { columna, .. } => vec![("Variable", columna, tema::tono(X))],
        _ => vec![],
    }
}
fn montaje(op: &Operacion) -> bool {
    matches!(
        op,
        Operacion::Tabla {
            modo: c::Shape::Assemble,
            ..
        }
    )
}
pub fn alto(paso: &crate::documento::Paso) -> f32 {
    let op = &paso.op;
    base(op)
        + FILA
            * (salidas(paso).count()
                + entradas(op).len()
                + usize::from(montaje(op))
                + usize::from(plegable(paso).is_some())) as f32
}
// egui consume la carga incluso si el tipo solicitado no coincide.
fn soltado<T: Send + Sync + 'static>(zona: &egui::Response) -> Option<std::sync::Arc<T>> {
    if egui::DragAndDrop::has_payload_of_type::<T>(&zona.ctx) {
        zona.dnd_release_payload::<T>()
    } else {
        None
    }
}

struct Variable {
    origen: String,
    nombre: String,
}
fn asignar(app: &mut App, id: String, indice: usize, col: String) {
    if !app.doc.columnas_entrada(&id).contains(&col) {
        app.notificar(crate::textos::tr(
            "La variable no llega a este nodo. Revisa la tabla de entrada.",
        ));
        return;
    }
    if indice == 0
        && let Some(Operacion::Calcular {
            columna,
            operando: Operando::Modelo {
                objetivo, extras, ..
            },
            ..
        }) = app.doc.paso(&id).map(|p| &p.op)
    {
        if objetivo == &col {
            app.notificar(crate::textos::tr(
                "La variable predicha no puede ser también predictora.",
            ));
            return;
        }
        if columna == &col || extras.contains(&col) {
            app.notificar(crate::textos::tr("Esta predictora ya está conectada."));
            return;
        }
        if extras.len() >= 11
            && !matches!(
                app.doc.paso(&id).unwrap().op,
                Operacion::Calcular {
                    operador: c::Arithmetic::Linear | c::Arithmetic::Ridge { .. },
                    ..
                }
            )
        {
            app.notificar(crate::textos::tr("Se admiten hasta 12 predictoras."));
            return;
        }
    }
    app.editar(|d| {
        let Some(p) = d.paso_mut(&id) else { return };
        match &mut p.op {
            Operacion::Calcular {
                columna,
                operando:
                    Operando::Modelo {
                        objetivo, extras, ..
                    },
                ..
            } => {
                if indice == 0 {
                    if columna.is_empty() {
                        *columna = col
                    } else {
                        extras.push(col);
                    }
                } else if &col == columna {
                    std::mem::swap(columna, objetivo);
                } else {
                    extras.retain(|v| v != &col);
                    *objetivo = col;
                }
            }
            Operacion::Supervivencia(q) => {
                if !q.columns().contains(&col.as_str()) {
                    match indice {
                        0 => q.time = col,
                        1 => q.event = col,
                        _ => match &mut q.method {
                            c::SurvivalMethod::LogRank(g) => *g = col,
                            c::SurvivalMethod::Cox(xs) => {
                                if indice - 2 < xs.len() {
                                    xs[indice - 2] = col
                                } else if xs.len() < 12 {
                                    xs.push(col)
                                }
                            }
                            _ => {}
                        },
                    }
                }
            }
            Operacion::Contraste(c::Hypothesis { x, y, .. }) | Operacion::Par { x, y, .. } => {
                if (indice == 0 && col == *y) || (indice == 1 && col == *x) {
                    std::mem::swap(x, y)
                } else if indice == 0 {
                    *x = col
                } else {
                    *y = col
                }
            }
            Operacion::Resumir { columna, .. } => *columna = col,
            _ => {}
        }
    });
    app.seleccionar(Some(id));
}

pub fn panel(app: &mut App, ui: &mut Ui) {
    if ui.ctx().content_rect().width() < 760. {
        ui.horizontal(|ui| cabecera(app, ui));
    }
    match app.modo {
        ModoLienzo::Lienzo => lienzo(app, ui),
        ModoLienzo::Lista => lista(app, ui),
    }
}

/// Abre la biblioteca hacia el destino natural. Sin datos, lleva al panel
/// «Operaciones» para consultar (no hay dónde añadir todavía).
pub fn anadir_operacion(app: &mut App) {
    match biblioteca::destino_por_defecto(app) {
        Some(destino) => {
            if let Destino::Despues(id) = &destino {
                app.seleccionar(Some(id.clone()));
            }
            app.paleta = Some(Paleta::nueva(destino, None));
        }
        None => {
            app.lateral = Lateral::Operaciones;
            app.ver_datos = Some(true);
            app.vista_estrecha = VistaEstrecha::Operaciones;
            app.biblioteca.enfocar_busqueda = true;
        }
    }
}

pub fn cabecera(app: &mut App, ui: &mut Ui) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let estrecho = ui.available_width() < 420.0;
        if estrecho {
            // Solo icono: el nombre accesible conserva el texto.
            if iconos::boton_icono(ui, Icono::Mas, t("lienzo.anadir_operacion")).clicked() {
                anadir_operacion(app);
            }
        } else if iconos::boton_primario(ui, Icono::Mas, t("lienzo.anadir_operacion"), true)
            .on_hover_text(t("lienzo.anadir_operacion.ayuda"))
            .clicked()
        {
            anadir_operacion(app);
        }
        ui.add_space(4.0);
        if app.modo == ModoLienzo::Lienzo {
            let r = if estrecho {
                iconos::boton_icono(ui, Icono::Encuadrar, t("lienzo.ver_todo"))
            } else {
                iconos::boton_con(ui, Icono::Encuadrar, t("lienzo.ver_todo"), true, false)
            };
            if r.on_hover_text(t("lienzo.encuadrar")).clicked() {
                app.encuadrar = true;
                app.zoom_manual = false;
            }
        }
        if !estrecho
            && app.modo == ModoLienzo::Lienzo
            && {
                let mut outputs = app
                    .doc
                    .pasos
                    .iter()
                    .filter(|p| !p.op.tipo().produce_tabla());
                let first = outputs.next().and_then(|p| p.entrada.as_ref());
                first.is_some()
                    && outputs.clone().count() >= 2
                    && outputs.all(|p| p.entrada.as_ref() == first)
            }
            && ui
                .button(if crate::textos::ingles() {
                    "Compact"
                } else {
                    "Compactar"
                })
                .clicked()
        {
            let ids = app
                .doc
                .pasos
                .iter()
                .filter(|p| !p.op.tipo().produce_tabla())
                .map(|p| p.id.clone())
                .collect::<Vec<_>>();
            app.disp
                .agrupar_resultados(&app.doc, &ids, app.tamano_lienzo);
            app.encuadrar = true;
            app.zoom_manual = false;
        }
        let lista = app.modo == ModoLienzo::Lista;
        let (icono, clave) = if lista {
            (Icono::Lienzo, "lienzo.modo.lienzo")
        } else {
            (Icono::Lista, "lienzo.modo.lista")
        };
        if iconos::boton_icono(ui, icono, t(clave)).clicked() {
            app.modo = if lista {
                ModoLienzo::Lienzo
            } else {
                ModoLienzo::Lista
            };
        }
    });
}

/// Rectángulo de escena que encuadra todas las tarjetas.
pub fn encuadre(app: &App) -> Option<Rect> {
    let mut r: Option<Rect> = None;
    for paso in &app.doc.pasos {
        let Some([x, y]) = app.disp.posiciones.get(&paso.id) else {
            continue;
        };
        let tarjeta = Rect::from_min_size(pos2(*x, *y), vec2(Disposicion::ANCHO, alto(paso)));
        r = Some(r.map_or(tarjeta, |a| a.union(tarjeta)));
    }
    r.map(|r| r.expand2(vec2(30.0, 36.0)))
}

/// Pasos del recorrido seleccionado: la cadena desde la tabla hasta él.
fn recorrido(app: &App) -> BTreeSet<PasoId> {
    app.sel
        .as_deref()
        .map(|s| app.doc.ancestros(s).into_iter().collect())
        .unwrap_or_default()
}

fn lienzo(app: &mut App, ui: &mut Ui) {
    app.disp.completar(&app.doc);
    let disponible = ui.available_rect_before_wrap();
    let cambio = (disponible.size() - app.tamano_lienzo).abs();
    if cambio.x > 1. || cambio.y > 1. {
        app.tamano_lienzo = disponible.size();
        let ids = std::mem::take(&mut app.disp.automaticos);
        if !ids.is_empty() {
            app.disp
                .agrupar_resultados(&app.doc, &ids, app.tamano_lienzo);
        }
        app.zoom_manual = false;
        app.encuadrar = true;
    }
    if app.encuadrar {
        if let Some(r) = encuadre(app) {
            // Encajar todo sin pasar del 100 % ni bajar del 30 % (las tarjetas
            // deben seguir leyéndose). Si ni así cabe, centrar la selección.
            let ajuste = (disponible.width() / r.width()).min(disponible.height() / r.height());
            let escala = ajuste.clamp(0.3, 1.0);
            let tam = disponible.size() / escala;
            let centro = match app.sel.as_ref().and_then(|s| app.disp.posiciones.get(s)) {
                // No cabe: la selección queda a la derecha y a su izquierda
                // la cadena de la que procede (el recorrido que la explica).
                Some([x, y]) if ajuste < 0.3 => {
                    let derecha = (x + Disposicion::ANCHO + 110.0).min(r.right());
                    let cy = if r.height() <= tam.y {
                        r.center().y
                    } else {
                        y + ALTO / 2.0
                    };
                    pos2(derecha - tam.x / 2.0, cy)
                }
                _ => r.center(),
            };
            app.escena = Rect::from_center_size(centro, tam);
        }
        app.encuadrar = false;
    }
    let zoom_antes = disponible.width() / app.escena.width().max(1.0);
    let mut escena = app.escena;
    let seleccion = app.sel.clone();
    let camino = recorrido(app);
    let mut accion: Option<AccionLienzo> = None;
    let mut a_pantalla = egui::emath::TSTransform::IDENTITY;

    rejilla(ui, disponible);
    let respuesta = egui::Scene::new()
        .zoom_range(0.3..=1.0)
        .show(ui, &mut escena, |ui| {
            if let Some(tr) = ui.ctx().layer_transform_to_global(ui.layer_id()) {
                a_pantalla = tr;
            }

            // Conexiones primero, para que queden debajo de las tarjetas.
            for paso in &app.doc.pasos {
                if app.studio.hidden(&paso.id){continue}
                let Some(entrada) = &paso.entrada else {
                    continue;
                };
                let (Some(a), Some(b), Some(pe)) = (
                    app.disp.posiciones.get(entrada),
                    app.disp.posiciones.get(&paso.id),
                    app.doc.paso(entrada),
                ) else {
                    continue;
                };
                let desde = pos2(a[0] + Disposicion::ANCHO, a[1] + base(&pe.op) / 2.0);
                let hasta = pos2(b[0], b[1] + base(&paso.op) / 2.0);
                let desde = match (&pe.op, &paso.op) {
                    (
                        Operacion::Calcular { nombre, .. },
                        Operacion::Tabla {
                            modo: c::Shape::Select | c::Shape::Assemble,
                            columnas,
                        },
                    ) if columnas.contains(nombre) => {
                        pos2(desde.x, a[1] + alto(pe) - FILA / 2.)
                    }
                    _ => desde,
                };
                if montaje(&paso.op) {
                    let ruta = app.doc.ancestros(entrada);
                    for (i, col) in salidas(paso).enumerate() {
                        let fin = pos2(b[0], b[1] + base(&paso.op) + (i as f32 + 0.5) * FILA);
                        let externa=paso.enlaces.get(col.as_str());
let ruta=externa.map_or(ruta.as_slice(),|e|std::slice::from_ref(&e.origen));
let col=externa.map_or(col.as_str(),|e|e.variable.as_str());
let origen = ruta.iter().rev().find_map(|pid| {
                            let op = &app.doc.paso(pid)?.op;
                            let [x, y] = *app.disp.posiciones.get(pid)?;
                            if matches!(op, Operacion::Fuente) {
                                return Some((
                                    pid,
                                    pos2(x + Disposicion::ANCHO, y + base(op) / 2.),
                                ));
                            }
                            let j=indice_salida(app.doc.paso(pid)?,col)?;
                            Some((
                                pid,
                                pos2(
                                    x + Disposicion::ANCHO,
                                    y + base(op)
                                        + (entradas(op).len() as f32 + j as f32 + 0.5) * FILA,
                                ),
                            ))
                        });
                        let (pid, inicio) = origen.unwrap_or((entrada, desde));
                        if pid != entrada && fin.x - inicio.x > Disposicion::ANCHO {
                            let margen = 14. + i as f32 * 3.;
                            let via = if inicio.y > a[1] + alto(pe) / 2. {
                                inicio.y.max(fin.y).max(a[1] + alto(pe)) + margen
                            } else {
                                inicio.y.min(fin.y).min(a[1]) - margen
                            };
                            let dx = 16. + i as f32 * 2.;
                            let puntos = [
                                inicio,
                                inicio + vec2(dx, 0.),
                                pos2(inicio.x + dx, via),
                                pos2(fin.x - dx, via),
                                fin - vec2(dx, 0.),
                                fin,
                            ];
                            let mut curva = vec![inicio];
                            for tramo in puntos.windows(3) {
                                let [a, b, c] = [tramo[0], tramo[1], tramo[2]];
                                let radio =
                                    (a.distance(b) * 0.45).min(c.distance(b) * 0.45).min(9.);
                                let antes = b + (a - b).normalized() * radio;
                                let despues = b + (c - b).normalized() * radio;
                                for k in 0..=5 {
                                    let t = k as f32 / 5.;
                                    curva.push(antes.lerp(b, t).lerp(b.lerp(despues, t), t));
                                }
                            }
                            curva.push(fin);
                            ui.painter().add(egui::Shape::line(
                                curva,
                                Stroke::new(1.6, crate::tema::tono(Color32::from_rgb(0, 116, 132))),
                            ));
                        } else {
                            conexion(ui, inicio, fin, true, false);
                        }
                    }
                    continue;
                }
                let canal=!paso.op.tipo().produce_tabla() && paso.enlaces.is_empty()
                    && hasta.x-desde.x>Disposicion::SEPARACION_X;
                let activo = camino.contains(&paso.id) && camino.contains(entrada);
                let puertos = entradas(&paso.op);
                if puertos.is_empty() {
                    if canal{
                        let color=if activo{tema::acento()}else{tema::borde_fuerte()};
                        ramal(ui,desde,hasta,color);
                    }else{conexion(ui, desde, hasta, activo, !camino.is_empty() && !activo);}
                }
                let mut cables: Vec<_> = puertos
                    .iter()
                    .enumerate()
                    .map(|(i, (_, n, c))| (i, *n, *c))
                    .collect();
                if let Operacion::Calcular {
                    operando: Operando::Modelo { extras, .. },
                    ..
                } = &paso.op
                {
                    cables.extend(extras.iter().map(|v| (0, v.as_str(), tema::tono(X))));
                }
                for (i, nombre, color) in cables {
                    if nombre.is_empty() {
                        continue;
                    }
                    let fin = pos2(b[0], b[1] + base(&paso.op) + (i as f32 + 0.5) * FILA);
                    let (pe, a, nombre) = if let Some(e) = paso.enlaces.get(nombre).or_else(||paso.op.enlace().filter(|_| matches!(&paso.op,Operacion::Calcular{columna,..} if columna==nombre)))
                    {
                        let (Some(p), Some(pos)) =
                            (app.doc.paso(&e.origen), app.disp.posiciones.get(&e.origen))
                        else {
                            continue;
                        };
                        (p, pos, e.variable.as_str())
                    } else {
                        (pe, a, nombre)
                    };
                    let desde = pos2(a[0] + Disposicion::ANCHO, a[1] + base(&pe.op) / 2.);
                    let inicio = indice_salida(pe,nombre)
                        .map_or(desde, |j| {
                            pos2(
                                desde.x,
                                a[1] + base(&pe.op)
                                    + (entradas(&pe.op).len() as f32 + j as f32 + 0.5) * FILA,
                            )
                        });
                    if canal {
                        let junction=pos2(inicio.x+22.,a[1]+alto(pe)/2.);
                        ui.painter().line_segment([inicio,junction],Stroke::new(1.6,color));
                        ramal(ui,junction,fin,color);
                        continue;
                    }
                    let dx = ((fin.x - inicio.x) * 0.45).max(28.);
                    ui.painter().add(CubicBezierShape::from_points_stroke(
                        [inicio, inicio + vec2(dx, 0.), fin - vec2(dx, 0.), fin],
                        false,
                        Color32::TRANSPARENT,
                        Stroke::new(2., color),
                    ));
                }
                // «+» para insertar entre pasos.
                let medio = if canal{hasta-vec2(16.,0.)}else{desde.lerp(hasta, 0.5)};
                let zona = Rect::from_center_size(medio, Vec2::splat(22.0));
                let r = ui.interact(zona, Id::unique(("insertar", &paso.id)), Sense::click());
                let cerca = ui.rect_contains_pointer(zona.expand(16.0));
                if cerca || r.has_focus() {
                    let color = if r.hovered() || r.has_focus() {
                        tema::acento()
                    } else {
                        tema::texto_suave()
                    };
                    ui.painter()
                        .circle(medio, 10.0, tema::panel(), Stroke::new(1.2, color));
                    iconos::pintar(
                        ui.painter(),
                        Rect::from_center_size(medio, Vec2::splat(13.0)),
                        Icono::Mas,
                        color,
                    );
                    if r.has_focus() {
                        ui.painter()
                            .circle_stroke(medio, 13.0, Stroke::new(2.0, tema::foco()));
                    }
                }
                r.widget_info(|| {
                    WidgetInfo::labeled(
                        Role::Button,
                        true,
                        tf("lienzo.insertar", &[("paso", t(paso.op.tipo().clave()))]),
                    )
                });
                if r.on_hover_text(t("lienzo.insertar.ayuda")).clicked() {
                    accion = Some(AccionLienzo::Paleta(Destino::Antes(paso.id.clone()), medio));
                }
            }
            for paso in &app.doc.pasos {
                if app.studio.hidden(&paso.id){continue}
                if let Some(a) = tarjeta(
                    app,
                    ui,
                    &paso.id,
                    seleccion.as_deref() == Some(paso.id.as_str()),
                ) {
                    accion = Some(a);
                }
            }
        });
    // Zoom cambiado a mano (rueda o gesto): a partir de ahora se respeta.
    let zoom_despues = disponible.width() / escena.width().max(1.0);
    if (zoom_despues / zoom_antes - 1.0).abs() > 0.01 {
        app.zoom_manual = true;
    }
    app.escena = escena;
    app.transformacion_lienzo = a_pantalla;

    if let Some(tabla) = soltado::<crate::datos::TablaArrastrada>(&respuesta.response) {
        app.activar_tabla(tabla.0);
        return;
    }
    if let Some(v) = soltado::<Variable>(&respuesta.response) {
        accion = Some(AccionLienzo::ConSalida(v.origen.clone(), v.nombre.clone()));
    }
    // Columna soltada desde el panel de datos.
    if let Some(columna) = soltado::<String>(&respuesta.response) {
        accion = Some(AccionLienzo::CalcularColumna((*columna).clone()));
    }
    if let Some(AccionLienzo::Montar(id, origen, col)) = &accion
        && let Some(p) = app.doc.paso(id)
        && let Some(actual) = &p.entrada
        && !app.doc.columnas_salida(id).is_empty()
        && !app.doc.es_ancestro(actual, origen)
        && !app.doc.es_ancestro(origen, actual)
    {
        accion = Some(AccionLienzo::Enlazar(
            id.clone(),
            2,
            origen.clone(),
            col.clone(),
        ));
    }
    match accion {
        Some(AccionLienzo::Montar(id, origen, col)) => {
            let actual = app.doc.paso(&id).unwrap().entrada.clone().unwrap();
            let elegidas = app.doc.columnas_salida(&id);
            let padre = if app.doc.es_ancestro(&origen, &actual) {
                &actual
            } else {
                &origen
            };
            let mut disponibles = app.doc.disponibles_para_montaje(padre);
            disponibles.extend(app.doc.paso(&id).unwrap().enlaces.keys().cloned());
            if app.doc.es_ancestro(&id, &origen)
                || (!elegidas.is_empty()
                    && !app.doc.es_ancestro(&actual, &origen)
                    && !app.doc.es_ancestro(&origen, &actual))
                || !elegidas
                    .iter()
                    .chain([&col])
                    .all(|c| disponibles.contains(c))
            {
                app.notificar(crate::textos::tr(
                    "Conecta variables disponibles en la misma rama de datos.",
                ));
            } else if elegidas.contains(&col) {
                app.notificar(crate::textos::tr("Esta variable ya está conectada."));
            } else {
                app.editar(|d| {
                    if padre != &actual && d.reconectar(&id, padre).is_err() {
                        return;
                    }
                    if let Some(p) = d.paso_mut(&id)
                        && let Operacion::Tabla { columnas, .. } = &mut p.op
                    {
                        columnas.push(col);
                    }
                });
                app.seleccionar(Some(id));
                app.encuadrar = true;
            }
        }
        Some(AccionLienzo::ConSalida(origen, col)) => {
            let mut nuevo = None;
            app.editar(|d| {
                nuevo = d
                    .agregar(
                        &origen,
                        Operacion::Tabla {
                            modo: c::Shape::Assemble,
                            columnas: vec![col],
                        },
                    )
                    .ok()
            });
            if let Some(n) = nuevo {
                app.seleccionar(Some(n));
                app.encuadrar = true;
            }
        }
        Some(AccionLienzo::Incluir(id, col)) => app.editar(|d| {
            let Some(p) = d.paso_mut(&id) else { return };
            let columnas = match &mut p.op {
                Operacion::Tabla { columnas, .. } => columnas,
                Operacion::Calcular { .. } => {
                    let Some(cols) = &mut p.conservar else { return };
                    cols
                }
                _ => return,
            };
            if !columnas.contains(&col) {
                columnas.push(col)
            }
        }),
        Some(AccionLienzo::Variable(id, i, nombre)) => asignar(app, id, i, nombre),
        Some(AccionLienzo::Enlazar(id, i, origen, variable)) => {
            let Some(paso) = app.doc.paso(&id) else {
                return;
            };
            let operador = match paso.op {
                Operacion::Calcular { operador, .. } => operador,
                Operacion::Tabla { .. } if i == 2 => c::Arithmetic::Linear,
                _ => return,
            };
            if app.doc.ancestros(&origen).iter().any(|p| {
                p == &id
                    || app
                        .doc
                        .paso(p)
                        .is_some_and(|p| !p.enlaces.is_empty() || p.op.enlace().is_some())
            }) {
                app.notificar(crate::textos::tr("Selecciona una rama sin cruces previos."));
                return;
            }
            if paso
                .enlaces
                .values()
                .chain(paso.op.enlace())
                .any(|e| e.origen == origen && e.variable == variable)
            {
                app.notificar(crate::textos::tr("Esta variable ya está conectada."));
                return;
            }
            if i != 2
                && !(i == 1 && operador == c::Arithmetic::Multinomial)
                && !app.doc.numericas(&origen).contains(&variable)
            {
                app.notificar(crate::textos::tr("Conecta una variable numérica."));
                return;
            }
            let Some(anterior) = paso.entrada.clone() else {
                let nombre = app.doc.nombre_libre(&origen, operador.output_name());
                app.editar(|d| {
                    if let Some(p) = d.paso_mut(&id)
                        && let Operacion::Calcular {
                            columna,
                            nombre: salida,
                            operando: Operando::Modelo { objetivo, .. },
                            ..
                        } = &mut p.op
                    {
                        p.entrada = Some(origen);
                        *salida = nombre;
                        if i == 0 {
                            *columna = variable
                        } else {
                            *objetivo = variable
                        }
                    }
                });
                app.seleccionar(Some(id));
                return;
            };
            if app.doc.mismas_filas(&anterior, &origen) {
                let mut nombre = variable.clone();
                let mut n = 2;
                let existentes = app.doc.columnas_salida(&id);
                while existentes.contains(&nombre) || paso.enlaces.contains_key(&nombre) {
                    nombre = format!("{variable}_{n}");
                    n += 1;
                }
                app.editar(|doc| {
                    let p = doc.paso_mut(&id).unwrap();
                    match &mut p.op {
                        Operacion::Calcular {
                            columna,
                            operando:
                                Operando::Modelo {
                                    objetivo, extras, ..
                                },
                            ..
                        } => {
                            if i == 1 {
                                *objetivo = nombre.clone()
                            } else if columna.is_empty() {
                                *columna = nombre.clone()
                            } else {
                                extras.push(nombre.clone())
                            }
                        }
                        Operacion::Tabla { columnas, .. } => columnas.push(nombre.clone()),
                        _ => return,
                    }
                    p.enlaces.insert(
                        nombre,
                        crate::documento::Enlace {
                            origen,
                            variable,
                            clave: c::SOURCE_ROW_KEY.into(),
                            unidad: None,
                        },
                    );
                });
                app.seleccionar(Some(id));
                return;
            }
            let (destino, origen, variable, nueva_y) = if i == 1 {
                let Operacion::Calcular {
                    columna,
                    operando: Operando::Modelo { enlace, .. },
                    ..
                } = &paso.op
                else {
                    return;
                };
                if enlace.is_some() || columna.is_empty() {
                    app.notificar(crate::textos::tr(
                        "Para cambiar de rama, desconecta las entradas primero.",
                    ));
                    return;
                }
                (origen, anterior, columna.clone(), Some(variable))
            } else {
                (anterior, origen, variable, None)
            };
            let x = app.doc.numericas(&origen);
            let y = app.doc.numericas(&destino);
            if i != 2 && !x.contains(&variable) {
                app.notificar(crate::textos::tr("Arrastra una columna numérica a X."));
                return;
            }
            let comunes: Vec<_> = x
                .iter()
                .filter(|c| (i == 2 || **c != variable) && y.contains(c))
                .collect();
            if comunes.is_empty() {
                app.notificar(crate::textos::tr(
                    "Conserva una clave numérica común, como el año, en ambas tablas.",
                ));
                return;
            }
            let clave = comunes
                .iter()
                .find(|c| {
                    matches!(
                        c.to_lowercase().as_str(),
                        "time_period" | "year" | "año" | "id"
                    )
                })
                .map(|c| c.to_string())
                .unwrap_or_default();
            let filtro = |rama: &str, campo: &str| app.doc.filtro_categoria(rama, campo);
            let unidad = app
                .doc
                .etiquetas("unit")
                .filter(|_| {
                    app.doc.columnas_salida(&origen).iter().any(|v| v == "unit")
                        && app
                            .doc
                            .columnas_salida(&destino)
                            .iter()
                            .any(|v| v == "unit")
                })
                .map(|labels| {
                    (
                        "unit".to_string(),
                        app.doc
                            .paso(&destino)
                            .and_then(|p| p.op.enlace())
                            .and_then(|e| e.unidad.as_ref())
                            .map(|(_, v)| v.clone())
                            .or_else(|| filtro(&destino, "unit"))
                            .or_else(|| filtro(&origen, "unit"))
                            .or_else(|| (labels.len() == 1).then(|| labels[0].clone()))
                            .unwrap_or_default(),
                    )
                });
            let extra = i == 2
                || paso.op.enlace().is_some()
                || (i == 0
                    && matches!(&paso.op,Operacion::Calcular{columna,..} if !columna.is_empty() && columna!=&clave));
            if extra && clave.is_empty() {
                app.notificar(crate::textos::tr(
                    "Conserva una clave común como TIME_PERIOD o id.",
                ));
                return;
            }
            let base = app
                .doc
                .filtro_categoria(&origen, "geo")
                .unwrap_or_else(|| origen.clone());
            let mut nombre = format!("{base} · {variable}");
            let mut n = 2;
            while app.doc.columnas_entrada(&id).contains(&nombre)
                || app.doc.columnas_salida(&id).contains(&nombre)
            {
                nombre = format!("{base} · {variable} {n}");
                n += 1;
            }
            let conexion = crate::documento::Enlace {
                origen,
                variable,
                clave,
                unidad,
            };
            app.editar(|d| {
                let Some(p) = d.paso_mut(&id) else { return };
                if extra {
                    match &mut p.op {
                        Operacion::Tabla { columnas, .. } => columnas.push(nombre.clone()),
                        Operacion::Calcular {
                            operando: Operando::Modelo { extras, .. },
                            ..
                        } => extras.push(nombre.clone()),
                        _ => return,
                    }
                    p.enlaces.insert(nombre, conexion);
                } else if let Operacion::Calcular {
                    operando:
                        Operando::Modelo {
                            enlace,
                            objetivo,
                            extras,
                            ..
                        },
                    ..
                } = &mut p.op
                {
                    if let Some(y) = nueva_y {
                        // Y defines the output row order. Keep all existing X inputs on their source branch.
                        for x in extras.iter_mut() {
                            if p.enlaces.contains_key(x) {
                                continue;
                            }
                            let nombre = format!("{base} · {x}");
                            p.enlaces.insert(
                                nombre.clone(),
                                crate::documento::Enlace {
                                    variable: x.clone(),
                                    ..conexion.clone()
                                },
                            );
                            if let Some(alias) = p.alias.remove(x) {
                                p.alias.insert(nombre.clone(), alias);
                            }
                            *x = nombre;
                        }
                        p.entrada = Some(destino);
                        *objetivo = y;
                    }
                    *enlace = Some(conexion);
                }
            });
            app.seleccionar(Some(id));
        }
        Some(AccionLienzo::Nombre(id, col)) => {
            if let Some(p) = app.doc.paso(&id) {
                app.renombrar = Some((id.clone(), col.clone(), p.nombre(&col).into()));
            }
            app.seleccionar(Some(id));
        }
        Some(AccionLienzo::RequiereSelector) => app.notificar(if crate::textos::ingles() {
            "Connect a variable from Select variables, a calculation or a new table."
        } else {
            "Conecta una salida de Elegir variables, un cálculo o una tabla creada."
        }),
        Some(AccionLienzo::Incompatible) => app.notificar(crate::textos::tr(
            "Conecta variables de la misma rama y anteriores al paso de destino.",
        )),
        Some(AccionLienzo::Seleccionar(id)) => app.seleccionar(Some(id)),
        Some(AccionLienzo::Expandir(id)) => {
            if let Some(paso) = app.doc.paso_mut(&id) {
                paso.expandido = !paso.expandido;
            }
            if !app.zoom_manual {
                app.encuadrar = true;
            }
        }
        Some(AccionLienzo::Mover(id, delta)) => {
            app.disp.automaticos.clear();
            if let Some(p) = app.disp.posiciones.get_mut(&id) {
                p[0] += delta.x;
                p[1] += delta.y;
            }
        }
        Some(AccionLienzo::Paleta(destino, escena_pos)) => {
            let pantalla = a_pantalla * escena_pos;
            let (Destino::Despues(id) | Destino::Antes(id)) = &destino;
            app.seleccionar(Some(id.clone()));
            app.paleta = Some(Paleta::nueva(destino, Some(pantalla)));
        }
        Some(AccionLienzo::Reconectar(id, nueva)) => {
            let mut error = None;
            app.editar(|d| error = d.reconectar(&id, &nueva).err());
            if error.is_some() {
                app.notificar(t("aviso.reconexion_invalida"));
            } else {
                app.seleccionar(Some(id));
            }
        }
        Some(AccionLienzo::CalcularColumna(columna)) => app.calcular_desde_columna(&columna),
        None => {}
    }
}

enum AccionLienzo {
    Expandir(String),
    Montar(String, String, String),
    ConSalida(String, String),
    Incluir(String, String),
    Variable(String, usize, String),
    Enlazar(String, usize, String, String),
    Nombre(String, String),
    Incompatible,
    RequiereSelector,
    Seleccionar(PasoId),
    Mover(PasoId, Vec2),
    Paleta(Destino, Pos2),
    Reconectar(PasoId, PasoId),
    CalcularColumna(String),
}

fn rejilla(ui: &Ui, r: Rect) {
    let paso = 32.0;
    let painter = ui.painter_at(r);
    let x0 = (r.left() / paso).floor() as i32;
    let x1 = (r.right() / paso).ceil() as i32;
    let y0 = (r.top() / paso).floor() as i32;
    let y1 = (r.bottom() / paso).ceil() as i32;
    if (x1 - x0) * (y1 - y0) > 40_000 {
        return;
    }
    for x in x0..=x1 {
        for y in y0..=y1 {
            painter.circle_filled(pos2(x as f32 * paso, y as f32 * paso), 1.0, tema::rejilla());
        }
    }
}

fn ramal(ui: &Ui, start: Pos2, end: Pos2, color: Color32) {
    let elbow = pos2(end.x - 32., start.y);
    ui.painter()
        .line_segment([start, elbow], Stroke::new(1.6, color));
    ui.painter().add(CubicBezierShape::from_points_stroke(
        [elbow, elbow + vec2(14., 0.), end - vec2(30., 0.), end],
        false,
        Color32::TRANSPARENT,
        Stroke::new(1.8, color),
    ));
}

fn conexion(ui: &Ui, desde: Pos2, hasta: Pos2, activa: bool, atenuada: bool) {
    let dx = ((hasta.x - desde.x) * 0.5).abs().max(40.0);
    let color = if activa {
        tema::acento()
    } else if atenuada {
        tema::borde_fuerte()
    } else {
        tema::tenue()
    };
    let ancho = if activa { 2.6 } else { 1.6 };
    ui.painter().add(CubicBezierShape::from_points_stroke(
        [desde, desde + vec2(dx, 0.0), hasta - vec2(dx, 0.0), hasta],
        false,
        Color32::TRANSPARENT,
        Stroke::new(ancho, color),
    ));
    // Punta de flecha en la entrada.
    let p = ui.painter();
    p.line_segment([hasta, hasta + vec2(-7.0, -5.0)], Stroke::new(ancho, color));
    p.line_segment([hasta, hasta + vec2(-7.0, 5.0)], Stroke::new(ancho, color));
}

/// Texto del estado con el dato clave, para lista y lector de pantalla.
pub fn texto_estado(app: &App, id: &str, estado: &EstadoPaso) -> String {
    let base = t(estado.clave()).to_owned();
    match app.dato_clave(id, estado) {
        Some(d) => format!("{base} · {d}"),
        None => base,
    }
}

/// Condición de la rama: el filtro más cercano aguas arriba, o «todas las filas».
pub fn condicion_rama(app: &App, id: &str) -> String {
    let filtro = app.doc.ancestros(id).into_iter().rev().find_map(|a| {
        match app.doc.paso(&a).map(|p| &p.op) {
            Some(Operacion::Filtrar { columna, condicion }) => {
                Some(catalogo::texto_condicion(columna, *condicion, &app.formato))
            }
            _ => None,
        }
    });
    match filtro {
        Some(c) => tf("tarjeta.rama", &[("condicion", &c)]),
        None => t("tarjeta.rama.todas").to_owned(),
    }
}

/// Cifra principal de un resultado (sin calcular nada: la del motor).
fn cifra_resultado(app: &App, step: &c::Step) -> Option<(String, u64)> {
    let f = &app.formato;
    match step {
        c::Step::Survival { survival: r, .. } => Some((crate::supervivencia::stat(r), r.n)),
        c::Step::Test { report, .. } => Some((crate::contrastes::p(report.p), report.n)),
        c::Step::Pair { value, n, .. } | c::Step::Mean { value, n, .. } => {
            Some((f.compacto(*value), *n))
        }
        c::Step::Summary { output, n, .. } => Some((
            match output {
                c::SummaryOutput::Count { value } => f.compacto(*value as f64),
                c::SummaryOutput::Scalar { value } => f.compacto(*value),
                c::SummaryOutput::Quartiles { q1, median, q3 } => {
                    format!(
                        "{} · {} · {}",
                        f.compacto(*q1),
                        f.compacto(*median),
                        f.compacto(*q3)
                    )
                }
            },
            *n,
        )),
        _ => None,
    }
}

fn tarjeta(app: &App, ui: &mut Ui, id: &str, seleccionada: bool) -> Option<AccionLienzo> {
    let paso = app.doc.paso(id)?;
    let [x, y] = *app.disp.posiciones.get(id)?;
    let tipo = paso.op.tipo();
    let es_resultado = !tipo.produce_tabla();
    let rect = Rect::from_min_size(pos2(x, y), vec2(Disposicion::ANCHO, alto(paso)));
    let estado = app.estado(id);
    let op_id = paso.op.id_catalogo();
    let categoria = catalogo::spec(op_id).map_or(c::Category::Data, |s| s.category);
    let color_cat = match &paso.op {
        Operacion::Supervivencia(_) => crate::supervivencia::color(),
        Operacion::Contraste(q) => crate::contrastes::color(q.kind),
        Operacion::Calcular { operador, .. } if operador.is_model() => {
            catalogo::familia(*operador).1
        }
        _ => tema::color_operacion(op_id, categoria),
    };
    let titulo = catalogo::titulo_paso(&paso.op, &app.formato);
    let resumen = match &paso.op {
        _ if paso.pendiente() => crate::textos::tr("Conecta X e Y").into(),
        Operacion::Calcular {
            operando: Operando::Modelo { extras, .. },
            ..
        } => {
            if extras.is_empty() {
                crate::textos::tr("1 predictora").to_owned()
            } else {
                if crate::textos::ingles() {
                    format!("{} predictors", 1 + extras.len())
                } else {
                    format!("{} predictoras", 1 + extras.len())
                }
            }
        }
        Operacion::Tabla {
            modo: c::Shape::Select | c::Shape::Assemble,
            ..
        } => String::new(),
        _ => app.resumen(id),
    };
    let mut estado_txt = texto_estado(app, id, &estado);
    if es_resultado {
        // La rama forma parte del resultado: también para lectores de pantalla.
        estado_txt = format!("{estado_txt}. {}", condicion_rama(app, id));
    }
    let mut accion = None;

    let r = ui.interact(rect, Id::unique(("tarjeta", id)), Sense::click_and_drag());
    r.widget_info(|| {
        WidgetInfo::selected(
            Role::Button,
            true,
            seleccionada,
            if crate::textos::ingles() {
                format!("{titulo}. {}. {estado_txt}.", app.resumen(id))
            } else {
                format!("{titulo}. {}. {estado_txt}", app.resumen(id))
            },
        )
    });
    if montaje(&paso.op) {
        if let Some(v) = soltado::<Variable>(&r) {
            accion = Some(AccionLienzo::Montar(
                id.into(),
                v.origen.clone(),
                v.nombre.clone(),
            ));
        } else if let Some(col) = soltado::<String>(&r) {
            accion = Some(AccionLienzo::Montar(
                id.into(),
                paso.entrada.clone().unwrap(),
                (*col).clone(),
            ));
        }
    } else if (paso.conservar.is_some()
        || matches!(
            paso.op,
            Operacion::Tabla {
                modo: c::Shape::Select,
                ..
            }
        ))
        && let Some(v) = soltado::<Variable>(&r)
    {
        if matches!(
            app.doc.paso(&v.origen).map(|p| &p.op),
            Some(Operacion::Calcular { .. })
        ) && app.doc.ancestros(&v.origen).iter().any(|a| a == id)
        {
            accion = Some(AccionLienzo::ConSalida(v.origen.clone(), v.nombre.clone()));
        } else if app.doc.ancestros(id).contains(&v.origen)
            && v.origen != id
            && app.doc.columnas_entrada(id).contains(&v.nombre)
        {
            accion = Some(AccionLienzo::Incluir(id.into(), v.nombre.clone()));
        } else {
            accion = Some(AccionLienzo::Incompatible);
        }
    }
    if r.clicked() || r.drag_started() || r.double_clicked() {
        accion = Some(AccionLienzo::Seleccionar(id.to_owned()));
    }
    if r.dragged() {
        accion = Some(AccionLienzo::Mover(id.to_owned(), r.drag_delta()));
    }

    let painter = ui.painter();
    // Sombra suave y cuerpo.
    let sombra = if seleccionada { 34 } else { 16 };
    painter.rect_filled(
        rect.translate(vec2(0.0, 3.0)).expand(1.0),
        12.0,
        Color32::from_black_alpha(sombra),
    );
    let borde = if seleccionada {
        Stroke::new(2.0, tema::acento())
    } else if r.hovered() {
        Stroke::new(1.0, tema::borde_fuerte())
    } else {
        Stroke::new(1.0, tema::borde())
    };
    painter.rect(rect, 11.0, tema::panel(), borde, StrokeKind::Inside);
    if r.has_focus() {
        tema::anillo_foco(painter, rect.expand(3.0), 14.0);
    }

    let completo = rect;
    let rect = Rect::from_min_size(completo.min, vec2(completo.width(), base(&paso.op)));
    // Insignia de estado (se pinta encima al final): reservar su ancho.
    let badge_ancho = if paso.pendiente() {
        0.
    } else {
        ancho_insignia(ui, &estado)
    };

    if es_resultado {
        // ── Resultado: cabecera teñida, cifra, unidad, n y rama ──
        let cab = Rect::from_min_size(rect.min, vec2(rect.width(), 30.0));
        painter.rect_filled(
            cab.shrink(1.0),
            CornerRadius {
                nw: 10,
                ne: 10,
                sw: 0,
                se: 0,
            },
            tema::tinte(color_cat),
        );
        iconos::pintar(
            painter,
            Rect::from_min_size(rect.min + vec2(12.0, 7.0), Vec2::splat(16.0)),
            match &paso.op {
                Operacion::Calcular { operador, .. } if operador.is_model() => {
                    catalogo::familia(*operador).2
                }
                _ => tema::icono_operacion(op_id),
            },
            color_cat,
        );
        let ancho_titulo = rect.width() - 46.0 - badge_ancho;
        texto_recortado(
            painter,
            rect.min + vec2(34.0, 15.0),
            &titulo,
            tema::fuente(tema::META).size + 0.5,
            color_cat,
            ancho_titulo,
        );
        let step = match &estado {
            EstadoPaso::Vigente(s) | EstadoPaso::Obsoleto(s) => Some(s),
            EstadoPaso::Ejecutando { anterior: Some(s) } => Some(s),
            _ => None,
        };
        let vigente = matches!(estado, EstadoPaso::Vigente(_));
        let unidad = match &paso.op {
            Operacion::Supervivencia(_) | Operacion::Contraste(_) | Operacion::Par { .. } => "",
            _ => paso.op.columna().unwrap_or_default(),
        };
        let (cifra, n) = step
            .and_then(|s| cifra_resultado(app, s))
            .map_or(("—".to_owned(), None), |(c, n)| (c, Some(n)));
        if let Some(c::Step::Survival { survival: r, .. }) = step
            && !r.terms.is_empty()
        {
            let t = &r.terms[0];
            texto_recortado(
                painter,
                pos2(rect.left() + 14., rect.bottom() - 42.),
                &format!("{} · {}", t.name, crate::contrastes::p(t.p)),
                14.,
                if vigente { color_cat } else { tema::tenue() },
                rect.width() - 28.,
            );
        }
        let color_cifra = if vigente {
            tema::texto()
        } else {
            tema::tenue()
        };
        let tam_cifra = if cifra.chars().count() > 9 {
            22.0
        } else {
            30.0
        };
        let galeria =
            painter.layout_no_wrap(cifra, egui::FontId::proportional(tam_cifra), color_cifra);
        let pos_cifra = rect.min + vec2(14.0, 38.0);
        let ancho_cifra = galeria.size().x;
        let alto_cifra = galeria.size().y;
        painter.galley(pos_cifra, galeria, color_cifra);
        if matches!(estado, EstadoPaso::Obsoleto(_)) {
            let y = pos_cifra.y + alto_cifra / 2.0;
            painter.line_segment(
                [pos2(pos_cifra.x, y), pos2(pos_cifra.x + ancho_cifra, y)],
                Stroke::new(1.5, tema::aviso()),
            );
        }
        texto_recortado(
            painter,
            pos2(
                pos_cifra.x + ancho_cifra + 8.0,
                pos_cifra.y + alto_cifra - 10.0,
            ),
            unidad,
            14.0,
            tema::texto_suave(),
            (rect.right() - 12.0 - pos_cifra.x - ancho_cifra - 8.0).max(0.0),
        );
        let meta = match n {
            Some(n) => tf("tarjeta.n", &[("n", &app.formato.numero(n as f64))]),
            None => String::new(),
        };
        let linea = if let Some(c::Step::Survival { survival: r, .. }) = step
            && !r.terms.is_empty()
        {
            format!(
                "{meta} · {}",
                r.terms
                    .iter()
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" + ")
            )
        } else if meta.is_empty() {
            condicion_rama(app, id)
        } else {
            format!("{meta} · {}", condicion_rama(app, id))
        };
        texto_recortado(
            painter,
            pos2(rect.left() + 14.0, rect.bottom() - 18.0),
            &linea,
            tema::fuente(tema::META).size,
            tema::texto_suave(),
            rect.width() - 28.0,
        );
    } else {
        // ── Transformación: barra de categoría, título, expresión, metadatos ──
        let barra = Rect::from_min_size(rect.min, vec2(5.0, rect.height()));
        painter.rect_filled(
            barra,
            CornerRadius {
                nw: 11,
                ne: 0,
                sw: 11,
                se: 0,
            },
            color_cat,
        );
        let cuadro = Rect::from_min_size(rect.min + vec2(16.0, 12.0), Vec2::splat(26.0));
        painter.rect_filled(cuadro, 7.0, tema::tinte(color_cat));
        iconos::pintar(
            painter,
            cuadro.shrink(5.0),
            match &paso.op {
                Operacion::Calcular { operador, .. } if operador.is_model() => {
                    catalogo::familia(*operador).2
                }
                _ => tema::icono_operacion(op_id),
            },
            color_cat,
        );
        texto_recortado(
            painter,
            pos2(cuadro.right() + 10.0, cuadro.center().y),
            &titulo,
            tema::fuente(tema::TITULO).size - 1.0,
            tema::texto(),
            rect.right() - cuadro.right() - 22.0 - badge_ancho,
        );
        texto_recortado_fuente(
            painter,
            pos2(rect.left() + 16.0, rect.top() + 54.0),
            &resumen,
            tema::fuente(tema::EXPRESION),
            tema::texto(),
            rect.width() - 30.0,
        );
        let meta = match &estado {
            EstadoPaso::Vigente(c::Step::Model { report, .. })
                if let Some(m) = &report.multiclass =>
            {
                if crate::textos::ingles() {
                    format!("Accuracy · {}%", app.formato.compacto(100. * m.accuracy))
                } else {
                    format!("Acierto · {} %", app.formato.compacto(100. * m.accuracy))
                }
            }
            EstadoPaso::Vigente(c::Step::Model { report, .. })
                if let Some(v) = report.fit.as_ref().and_then(|fit| fit.r2) =>
            {
                if crate::textos::ingles() {
                    format!(
                        "Training R² {}",
                        crate::formato::Formato {
                            decimales: 3,
                            ..app.formato
                        }
                        .numero(v)
                    )
                } else {
                    format!(
                        "R² de ajuste  {}",
                        crate::formato::Formato {
                            decimales: 3,
                            ..app.formato
                        }
                        .numero(v)
                    )
                }
            }
            _ => app.dato_clave(id, &estado).unwrap_or_default(),
        };
        let color_meta = if matches!(estado, EstadoPaso::Vigente(_)) {
            tema::texto_suave()
        } else {
            tema::tenue()
        };
        let ancho_meta = texto_recortado(
            painter,
            pos2(rect.left() + 16.0, rect.bottom() - 16.0),
            &meta,
            tema::fuente(tema::META).size,
            color_meta,
            rect.width() - 30.0,
        );
        if matches!(estado, EstadoPaso::Obsoleto(_)) && ancho_meta > 0.0 {
            let y = rect.bottom() - 16.0;
            painter.line_segment(
                [
                    pos2(rect.left() + 16.0, y),
                    pos2(rect.left() + 16.0 + ancho_meta, y),
                ],
                Stroke::new(1.0, tema::aviso()),
            );
        }
    }

    if !paso.pendiente() {
        insignia(ui, rect, &estado);
    }

    let rect = completo;
    let entradas = entradas(&paso.op);
    let centro_fila = |i: usize| y + base(&paso.op) + (i as f32 + 0.5) * FILA;
    for (i, (rol, nombre, color)) in entradas.iter().enumerate() {
        let cy = centro_fila(i);
        let mut nombres = paso.nombre(nombre).to_string();
        if i == 0
            && let Operacion::Calcular {
                operando: Operando::Modelo { extras, .. },
                ..
            } = &paso.op
        {
            for extra in extras {
                nombres.push_str(", ");
                nombres.push_str(paso.nombre(extra));
            }
        }
        let zone = Rect::from_min_size(pos2(x - 8., cy - 12.), vec2(rect.width(), 24.));
        let drop = ui.interact(
            zone,
            Id::unique(("entrada_variable", id, i)),
            Sense::click(),
        );
        painter.rect_filled(zone.shrink2(vec2(9., 1.)), 5., tema::tinte(*color));
        painter.circle_filled(
            pos2(x, cy),
            if drop.contains_pointer() { 8. } else { 5. },
            *color,
        );
        texto_recortado(
            painter,
            pos2(x + 12., cy),
            &if nombres.is_empty() {
                if matches!(paso.op, Operacion::Supervivencia(_)) {
                    (*rol).into()
                } else if i == 0 {
                    crate::textos::tr("X (predictoras)").into()
                } else {
                    crate::textos::tr("Y (predicha)").into()
                }
            } else if *rol == crate::textos::tr("X · Predictoras") {
                if crate::textos::ingles() {
                    format!("X {nombres}")
                } else {
                    format!("X   {nombres}")
                }
            } else {
                format!(
                    "{}   {nombres}",
                    if *rol == crate::textos::tr("Y · Predicha") {
                        "Y"
                    } else {
                        rol
                    }
                )
            },
            13.,
            *color,
            rect.width() - 24.,
        );
        drop.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{rol} · {nombres}")));
        if drop.double_clicked() && !nombre.is_empty() {
            accion = Some(AccionLienzo::Nombre(id.into(), nombre.to_string()));
        } else if drop.clicked() {
            accion = Some(AccionLienzo::Seleccionar(id.into()));
        }
        if let Some(v) = soltado::<Variable>(&drop) {
            accion =
                Some(
                    if app.doc.ancestros(id).contains(&v.origen)
                        && v.origen != id
                        && app.doc.columnas_entrada(id).contains(&v.nombre)
                    {
                        AccionLienzo::Variable(id.into(), i, v.nombre.clone())
                    } else if matches!(
                        paso.op,
                        Operacion::Calcular {
                            operando: Operando::Modelo { .. },
                            ..
                        }
                    ) && !app.doc.ancestros(&v.origen).iter().any(|p| {
                        p == id || app.doc.paso(p).is_some_and(|p| p.op.enlace().is_some())
                    }) {
                        AccionLienzo::Enlazar(id.into(), i, v.origen.clone(), v.nombre.clone())
                    } else {
                        AccionLienzo::Incompatible
                    },
                );
        } else if let Some(v) = soltado::<String>(&drop) {
            accion = if matches!(
                paso.op,
                Operacion::Calcular {
                    operando: Operando::Modelo { .. },
                    ..
                }
            ) {
                Some(AccionLienzo::RequiereSelector)
            } else {
                Some(AccionLienzo::Variable(id.into(), i, (*v).clone()))
            };
        }
        if !nombres.is_empty() && !ui.input(|i| i.pointer.any_down()) {
            drop.on_hover_text(format!(
                "{rol} · {nombres}\nDoble clic para cambiar el nombre."
            ));
        }
    }
    for (i, original) in salidas(paso).enumerate() {
        let col = paso.alias.get(original).unwrap_or(original);
        let cy = centro_fila(entradas.len() + i);
        let zona = Rect::from_min_size(pos2(x + 8., cy - 12.), vec2(rect.width(), 24.));
        let salida = ui.interact(
            zona,
            Id::unique(("salida_variable", id, i)),
            Sense::click_and_drag(),
        );
        if salida.double_clicked() && matches!(paso.op, Operacion::Tabla { .. }) {
            accion = Some(AccionLienzo::Nombre(id.into(), original.clone()));
        } else if salida.clicked() {
            accion = Some(AccionLienzo::Seleccionar(id.into()));
        }
        salida.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                if crate::textos::ingles() {
                    format!("Connect {col}")
                } else {
                    format!("Conectar {col}")
                },
            )
        });
        salida.dnd_set_drag_payload(Variable {
            origen: id.to_owned(),
            nombre: col.clone(),
        });
        painter.rect_filled(zona.shrink2(vec2(9., 1.)), 5., tema::tinte(color_cat));
        texto_recortado(
            painter,
            pos2(x + 22., cy),
            col,
            13.,
            color_cat,
            rect.width() - 38.,
        );
        if montaje(&paso.op) {
            painter.circle_filled(pos2(x, cy), 5., color_cat);
        }
        painter.circle_filled(pos2(rect.right(), cy), 5., color_cat);
        if salida.dragged()
            && let Some(pos) = salida.interact_pointer_pos()
        {
            conexion(ui, pos2(rect.right(), cy), pos, true, false);
        }
        salida.on_hover_text(if matches!(paso.op, Operacion::Calcular { .. }) {
            crate::textos::tr(
                "Suelta en el lienzo para crear una tabla o conecta la salida a una tabla vacía.",
            )
        } else {
            crate::textos::tr("Arrastra para conectar. Doble clic para cambiar el nombre.")
        });
    }
    if montaje(&paso.op) {
        let cy = centro_fila(salidas(paso).count());
        let zona = Rect::from_center_size(
            pos2(rect.center().x, cy),
            vec2(rect.width() - 18., FILA - 4.),
        );
        painter.rect_filled(zona, 5., tema::tinte(color_cat));
        painter.circle_stroke(pos2(x, cy), 5., Stroke::new(1.6, color_cat));
        texto_recortado(
            painter,
            pos2(x + 16., cy),
            crate::textos::tr("+ Conectar variable"),
            13.,
            color_cat,
            rect.width() - 24.,
        );
        let conectar = ui.interact(zona, Id::unique(("montar", id)), Sense::hover());
        conectar.widget_info(|| {
            WidgetInfo::labeled(
                Role::Label,
                true,
                crate::textos::tr("Conectar variable aquí"),
            )
        });
    }
    if let Some(n) = plegable(paso) {
        let zona = Rect::from_center_size(
            pos2(rect.center().x, rect.bottom() - FILA / 2.),
            vec2(rect.width() - 18., FILA - 4.),
        );
        let boton = ui
            .interact(zona, Id::unique(("expandir", id)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let label = match (paso.expandido, crate::textos::ingles()) {
            (true, true) => "Show fewer".to_owned(),
            (true, false) => "Mostrar menos".to_owned(),
            (false, true) => format!("Show all {n} variables"),
            (false, false) => format!("Ver las {n} variables"),
        };
        boton.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        if boton.hovered() {
            painter.rect_filled(zona, 4., tema::tinte(color_cat));
        }
        texto_recortado(
            painter,
            pos2(x + 16., zona.center().y),
            &label,
            13.,
            color_cat,
            rect.width() - 44.,
        );
        let c = pos2(zona.right() - 12., zona.center().y);
        let dy = if paso.expandido { -3. } else { 3. };
        for dx in [-5., 5.] {
            painter.line_segment(
                [c + vec2(dx, -dy / 2.), c + vec2(0., dy / 2.)],
                (1.5, color_cat),
            );
        }
        if boton.clicked() {
            accion = Some(AccionLienzo::Expandir(id.into()));
        }
    }
    // Puerto de entrada.
    if !montaje(&paso.op) && paso.entrada.is_some() && entradas.is_empty() {
        painter.circle(
            pos2(rect.left(), rect.top() + base(&paso.op) / 2.),
            5.0,
            tema::panel(),
            Stroke::new(1.5, tema::tenue()),
        );
    }
    // Puerto de salida: «+» para añadir y arrastre para reconectar.
    if tipo.produce_tabla() {
        let centro = pos2(rect.right(), rect.top() + base(&paso.op) / 2.);
        let zona = Rect::from_center_size(centro, Vec2::splat(PUERTO * 2.4));
        let pr = ui.interact(zona, Id::unique(("salida", id)), Sense::click_and_drag());
        let color = if pr.hovered() || pr.has_focus() || seleccionada {
            tema::acento()
        } else {
            tema::texto_suave()
        };
        ui.painter()
            .circle(centro, PUERTO, tema::panel(), Stroke::new(1.6, color));
        iconos::pintar(
            ui.painter(),
            Rect::from_center_size(centro, Vec2::splat(11.0)),
            Icono::Mas,
            color,
        );
        if pr.has_focus() {
            ui.painter()
                .circle_stroke(centro, PUERTO + 3.0, Stroke::new(2.0, tema::foco()));
        }
        pr.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                tf("lienzo.anadir", &[("paso", &titulo)]),
            )
        });
        let pr = pr.on_hover_text(t("lienzo.anadir.ayuda"));
        if pr.clicked() {
            accion = Some(AccionLienzo::Paleta(
                Destino::Despues(id.to_owned()),
                centro + vec2(16.0, 0.0),
            ));
        }
        if pr.dragged()
            && let Some(puntero) = pr.interact_pointer_pos()
        {
            conexion(ui, centro, puntero, true, false);
        }
        if pr.drag_stopped()
            && let Some(puntero) = pr.interact_pointer_pos()
        {
            let destino = app.doc.pasos.iter().find(|p| {
                p.id != id
                    && app.disp.posiciones.get(&p.id).is_some_and(|[x, y]| {
                        Rect::from_min_size(pos2(*x, *y), vec2(Disposicion::ANCHO, alto(p)))
                            .contains(puntero)
                    })
            });
            if let Some(d) = destino {
                accion = Some(AccionLienzo::Reconectar(d.id.clone(), id.to_owned()));
            }
        }
    }
    accion
}

fn texto_insignia(estado: &EstadoPaso) -> &'static str {
    match estado {
        EstadoPaso::Bloqueado { .. } => t("tarjeta.bloqueado"),
        otro => t(otro.clave()),
    }
}

fn ancho_insignia(ui: &Ui, estado: &EstadoPaso) -> f32 {
    if matches!(estado, EstadoPaso::Vigente(_)) {
        return 0.0;
    }
    let galeria = ui.painter().layout_no_wrap(
        texto_insignia(estado).to_owned(),
        egui::FontId::proportional(11.5),
        Color32::PLACEHOLDER,
    );
    galeria.size().x + 38.0
}

/// Insignia de estado en la esquina superior derecha, solo si hay algo que
/// contar (calcula, desactualizado, error, bloqueado…).
fn insignia(ui: &Ui, rect: Rect, estado: &EstadoPaso) {
    if matches!(estado, EstadoPaso::Vigente(_)) {
        return;
    }
    let (icono, color, fondo) = tema::estado(estado);
    let texto = texto_insignia(estado);
    let painter = ui.painter();
    let galeria = painter.layout_no_wrap(texto.to_owned(), egui::FontId::proportional(11.5), color);
    let ancho = galeria.size().x + 30.0;
    let caja = Rect::from_min_size(
        pos2(rect.right() - ancho - 8.0, rect.top() + 7.0),
        vec2(ancho, 18.0),
    );
    painter.rect_filled(caja, 9.0, fondo);
    let ic = Rect::from_min_size(caja.min + vec2(6.0, 2.0), Vec2::splat(14.0));
    if matches!(estado, EstadoPaso::Ejecutando { .. }) {
        let tiempo = ui.input(|i| i.time) as f32;
        let centro = ic.center();
        painter.add(egui::Shape::line(
            (0..10)
                .map(|i| {
                    let ang = tiempo * 5.0 + i as f32 * 0.45;
                    centro + vec2(ang.cos(), ang.sin()) * 4.5
                })
                .collect(),
            Stroke::new(1.6, color),
        ));
    } else {
        iconos::pintar(painter, ic, icono, color);
    }
    painter.galley(
        pos2(ic.right() + 4.0, caja.center().y - galeria.size().y / 2.0),
        galeria,
        color,
    );
}

/// Texto de una línea recortado con «…» al ancho dado, centrado en `y`.
/// Devuelve el ancho pintado.
fn texto_recortado(
    painter: &egui::Painter,
    pos: Pos2,
    texto: &str,
    tam: f32,
    color: Color32,
    ancho: f32,
) -> f32 {
    texto_recortado_fuente(
        painter,
        pos,
        texto,
        egui::FontId::proportional(tam),
        color,
        ancho,
    )
}

fn texto_recortado_fuente(
    painter: &egui::Painter,
    pos: Pos2,
    texto: &str,
    fuente: egui::FontId,
    color: Color32,
    ancho: f32,
) -> f32 {
    if texto.is_empty() || ancho <= 0.0 {
        return 0.0;
    }
    let mut trabajo = egui::text::LayoutJob::simple_singleline(texto.to_owned(), fuente, color);
    trabajo.wrap = egui::text::TextWrapping::truncate_at_width(ancho);
    let galeria = painter.layout_job(trabajo);
    let w = galeria.size().x;
    painter.galley(pos2(pos.x, pos.y - galeria.size().y / 2.0), galeria, color);
    w
}

fn lista(app: &mut App, ui: &mut Ui) {
    let mut accion: Option<AccionLienzo> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new().inner_margin(16).show(ui, |ui| {
                ui.label(RichText::new(t("lista.ayuda")).color(tema::texto_suave()));
                ui.add_space(8.0);
                for (n, (id, nivel)) in app.doc.orden().into_iter().enumerate() {
                    let Some(paso) = app.doc.paso(&id) else {
                        continue;
                    };
                    let estado = app.estado(&id);
                    let (icono_estado, color_estado, _) = tema::estado(&estado);
                    let seleccionado = app.sel.as_deref() == Some(id.as_str());
                    let entrada = paso
                        .entrada
                        .as_deref()
                        .and_then(|e| app.doc.paso(e))
                        .map(|p| {
                            tf(
                                "lista.desde",
                                &[("paso", &catalogo::titulo_paso(&p.op, &app.formato))],
                            )
                        })
                        .unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.add_space(nivel as f32 * 28.0);
                        let texto = format!(
                            "{}. {} — {}",
                            n + 1,
                            catalogo::titulo_paso(&paso.op, &app.formato),
                            app.resumen(&id)
                        );
                        let b = ui.add(
                            egui::Button::selectable(seleccionado, RichText::new(texto).size(14.5))
                                .min_size(vec2(320.0, 30.0)),
                        );
                        if b.clicked() {
                            accion = Some(AccionLienzo::Seleccionar(id.clone()));
                        }
                        if seleccionado && ui.memory(|m| m.focused().is_none()) {
                            b.request_focus();
                        }
                        iconos::en_linea(ui, icono_estado, color_estado);
                        ui.label(
                            RichText::new(texto_estado(app, &id, &estado)).color(color_estado),
                        );
                        if !entrada.is_empty() {
                            ui.label(tema::meta(entrada));
                        }
                        if paso.op.tipo().produce_tabla()
                            && iconos::boton_icono(
                                ui,
                                Icono::Mas,
                                &tf("lienzo.anadir", &[("paso", t(paso.op.tipo().clave()))]),
                            )
                            .clicked()
                        {
                            accion = Some(AccionLienzo::Paleta(
                                Destino::Despues(id.clone()),
                                Pos2::ZERO,
                            ));
                        }
                    });
                }
            });
        });
    match accion {
        Some(AccionLienzo::Seleccionar(id)) => app.seleccionar(Some(id)),
        Some(AccionLienzo::Paleta(destino, _)) => {
            if let Destino::Despues(id) = &destino {
                app.seleccionar(Some(id.clone()));
            }
            app.paleta = Some(Paleta::nueva(destino, None));
        }
        _ => {}
    }
}
