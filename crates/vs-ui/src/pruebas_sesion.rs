//! Pruebas de la sesión contra el motor simulado: recorrido P0, revisiones
//! obsoletas, cancelación, cola llena y desconexión.

use crate::documento::{Dataset, Documento, Operacion, PasoId};
use crate::errores::{self, Accion};
use crate::sesion::{EstadoMotor, EstadoPaso, Importacion, Sesion};
use crate::simulado::{Control, Simulado};
use std::sync::Arc;
use std::time::{Duration, Instant};
use vs_contract as c;

struct Banco {
    sesion: Sesion,
    control: Control,
    doc: Documento,
    reloj: Instant,
}

impl Banco {
    fn nuevo() -> Self {
        let (motor, control) = Simulado::nuevo(Arc::new(|| {}));
        Self {
            sesion: Sesion::nueva(Box::new(motor)),
            control,
            doc: Documento::default(),
            reloj: Instant::now(),
        }
    }

    /// Avanza el reloj lo suficiente para enviar y recoge eventos.
    fn paso(&mut self) {
        self.reloj += Duration::from_secs(1);
        self.sesion.tick(self.reloj, &self.doc);
        self.sesion.recibir(&self.doc);
        self.sesion.tick(self.reloj, &self.doc);
        self.sesion.recibir(&self.doc);
    }

    fn editar(&mut self, f: impl FnOnce(&mut Documento)) {
        f(&mut self.doc);
        self.sesion.documento_cambiado(self.reloj);
    }

    fn importar_scores(&mut self) -> PasoId {
        self.sesion.importar("contract/scores.csv".into());
        self.paso();
        let Importacion::Revisar { ejemplos, .. } = &self.sesion.importacion else {
            panic!("se esperaba revisión: {:?}", self.sesion.importacion);
        };
        assert_eq!(ejemplos.as_ref().map(|p| p.rows.len()), Some(5));
        let (ruta, importado) = self.sesion.confirmar_importacion().unwrap();
        let nombre = ruta.file_name().unwrap().to_string_lossy().into_owned();
        let mut id = String::new();
        self.editar(|d| id = d.usar_dataset(Dataset::desde_importado(&importado, nombre)));
        id
    }

    /// Recorrido de producto 1–4.
    fn recorrido(&mut self) -> [PasoId; 4] {
        let s = self.importar_scores();
        let mut ids = Vec::new();
        self.editar(|d| {
            let c = d
                .agregar(&s, Operacion::calcular("aciertos", 2.0, "puntos"))
                .unwrap();
            let f = d.agregar(&c, Operacion::filtrar("puntos", 4.0)).unwrap();
            let m = d.agregar(&f, Operacion::media("puntos")).unwrap();
            ids = vec![c, f, m];
        });
        self.paso();
        [s, ids[0].clone(), ids[1].clone(), ids[2].clone()]
    }

    fn umbral(&mut self, f: &str, valor: f64) {
        self.editar(|d| {
            if let Some(Operacion::Filtrar { condicion, .. }) = d.paso_mut(f).map(|p| &mut p.op) {
                *condicion =
                    crate::documento::Condicion::Comparar(vs_contract::Comparison::Ge, valor);
            }
        });
    }

    fn media(&self, m: &str) -> Option<f64> {
        match self.sesion.estado(&self.doc, m) {
            EstadoPaso::Vigente(c::Step::Mean { value, .. }) => Some(value),
            _ => None,
        }
    }
}

#[test]
fn recorrido_completo_con_motor_simulado() {
    let mut b = Banco::nuevo();
    let [s, d, f, m] = b.recorrido();
    assert_eq!(b.media(&m), Some(6.0));
    assert!(matches!(
        b.sesion.estado(&b.doc, &s),
        EstadoPaso::Vigente(c::Step::Source { rows: 5, .. })
    ));
    assert!(matches!(
        b.sesion.estado(&b.doc, &d),
        EstadoPaso::Vigente(c::Step::Derive {
            rows: 5,
            missing_output: 1,
            ..
        })
    ));
    assert!(matches!(
        b.sesion.estado(&b.doc, &f),
        EstadoPaso::Vigente(c::Step::Filter {
            rows: 3,
            excluded_false: 1,
            excluded_missing: 1,
            ..
        })
    ));
    // Vista previa del filtro.
    b.sesion.mostrar(Some((f.clone(), 0)));
    b.paso();
    let (vista, vigente) = b.sesion.vista_de(&b.doc, &f).unwrap();
    assert!(vigente);
    assert_eq!(vista.pagina.total, 3);
    assert_eq!(
        vista.pagina.rows.iter().map(|r| r.id).collect::<Vec<_>>(),
        [2, 4, 5]
    );
}

#[test]
fn una_respuesta_tardia_no_sustituye_a_la_reciente() {
    let mut b = Banco::nuevo();
    let [_, _, f, m] = b.recorrido();
    b.control.manual(true);
    // El motor ya había terminado cuando llega la cancelación.
    b.control.cancelacion_tardia(true);
    b.umbral(&f, 4.5);
    b.paso(); // revisión intermedia retenida
    b.umbral(&f, 6.0);
    b.paso();
    // Llega primero la más reciente y después la antigua, que termina «bien».
    b.control.entregar_invertido();
    let descartados = b.sesion.descartados;
    b.sesion.recibir(&b.doc);
    assert_eq!(b.media(&m), Some(7.0));
    assert!(b.sesion.descartados > descartados);
    assert_eq!(b.control.activos(), 0, "sin trabajos huérfanos");
}

#[test]
fn respuesta_de_revision_antigua_aunque_termine_bien() {
    let mut b = Banco::nuevo();
    let [_, _, f, m] = b.recorrido();
    b.control.manual(true);
    b.umbral(&f, 6.0);
    b.paso();
    let viejos = b.control.retenidos();
    // Edición nueva antes de que llegue el resultado: cancela y descarta.
    b.umbral(&f, 4.0);
    assert!(viejos.iter().all(|j| b.control.cancelados().contains(j)));
    b.paso();
    b.control.entregar_todo();
    b.sesion.recibir(&b.doc);
    assert_eq!(b.media(&m), Some(6.0));
}

#[test]
fn ninguna_fila_cumple_el_filtro() {
    let mut b = Banco::nuevo();
    let [_, _, f, m] = b.recorrido();
    b.umbral(&f, 10.0);
    // Mientras se recalcula nunca se presenta el 6 como vigente.
    assert!(matches!(
        b.sesion.estado(&b.doc, &m),
        EstadoPaso::Ejecutando { .. }
    ));
    b.paso();
    let fallo = b.sesion.fallo(&b.doc, &m).expect("error en la media");
    assert_eq!(fallo.error.code, "NO_VALID_VALUES");
    assert_eq!(b.media(&m), None);
    // Se evaluó también la entrada para situar el problema.
    assert!(matches!(
        b.sesion.estado(&b.doc, &f),
        EstadoPaso::Vigente(c::Step::Filter { rows: 0, .. })
    ));
    let mensaje = errores::traducir(&fallo.error, &b.doc);
    assert_eq!(
        mensaje.accion.map(|(_, a)| a),
        Some(Accion::EditarPaso(f.clone()))
    );
    assert!(
        mensaje.detalle.contains("puntos ≥ 10"),
        "{}",
        mensaje.detalle
    );
    // Volver a 6 da 7.
    b.umbral(&f, 6.0);
    b.paso();
    assert_eq!(b.media(&m), Some(7.0));
}

#[test]
fn las_ramas_independientes_conservan_su_resultado() {
    let mut b = Banco::nuevo();
    let [_, d, f, m] = b.recorrido();
    let mut otra = String::new();
    b.editar(|doc| otra = doc.agregar(&d, Operacion::media("puntos")).unwrap());
    b.paso();
    assert_eq!(b.media(&otra), Some(5.0));
    b.control.manual(true);
    b.umbral(&f, 6.0);
    // La rama sin filtro sigue vigente mientras se recalcula la otra.
    assert_eq!(b.media(&otra), Some(5.0));
    assert!(matches!(
        b.sesion.estado(&b.doc, &m),
        EstadoPaso::Ejecutando { anterior: Some(_) }
    ));
    b.paso();
    b.control.entregar_todo();
    b.sesion.recibir(&b.doc);
    assert_eq!(b.media(&m), Some(7.0));
    assert_eq!(b.media(&otra), Some(5.0));
}

#[test]
fn cancelar_y_reintentar() {
    let mut b = Banco::nuevo();
    let [_, _, f, m] = b.recorrido();
    b.control.manual(true);
    b.umbral(&f, 6.0);
    b.paso();
    assert!(b.sesion.calculando());
    b.sesion.cancelar_calculos(&b.doc);
    b.sesion.recibir(&b.doc);
    assert_eq!(b.sesion.estado(&b.doc, &m), EstadoPaso::Cancelado);
    assert_eq!(b.control.activos(), 0);
    assert!(!b.sesion.calculando());
    b.control.manual(false);
    b.sesion.reintentar(b.reloj);
    b.paso();
    assert_eq!(b.media(&m), Some(7.0));
}

#[test]
fn cancelar_importacion_larga_y_reintentar() {
    let mut b = Banco::nuevo();
    b.sesion.importar("lento.csv".into());
    b.sesion.recibir(&b.doc);
    assert!(matches!(
        b.sesion.importacion,
        Importacion::EnCurso {
            progreso: Some(_),
            ..
        }
    ));
    b.sesion.cancelar_importacion();
    b.sesion.recibir(&b.doc);
    assert!(matches!(
        b.sesion.importacion,
        Importacion::Cancelada { .. }
    ));
    assert_eq!(b.control.activos(), 0, "sin trabajos huérfanos");
    b.importar_scores();
    assert!(b.doc.dataset.is_some());
}

#[test]
fn csv_invalido_no_modifica_el_proyecto() {
    let mut b = Banco::nuevo();
    let [_, _, _, m] = b.recorrido();
    let antes = b.doc.clone();
    b.sesion.importar("roto.csv".into());
    b.paso();
    let Importacion::Error { fallo, .. } = &b.sesion.importacion else {
        panic!()
    };
    let mensaje = errores::traducir(&fallo.error, &b.doc);
    assert_eq!(mensaje.codigo, "INVALID_CSV");
    assert!(mensaje.detalle.contains('4') && mensaje.detalle.contains("aciertos"));
    assert_eq!(mensaje.accion.map(|(_, a)| a), Some(Accion::ElegirArchivo));
    assert_eq!(b.doc, antes);
    assert_eq!(b.media(&m), Some(6.0));
}

#[test]
fn cola_llena_se_reintenta_sola() {
    let mut b = Banco::nuevo();
    let [_, _, f, m] = b.recorrido();
    b.control.rechazar(2);
    b.umbral(&f, 6.0);
    b.reloj += Duration::from_secs(1);
    b.sesion.tick(b.reloj, &b.doc);
    assert_eq!(b.sesion.estado_motor, EstadoMotor::Saturado);
    assert!(matches!(
        b.sesion.estado(&b.doc, &m),
        EstadoPaso::Ejecutando { .. }
    ));
    b.paso();
    b.paso();
    assert_eq!(b.sesion.estado_motor, EstadoMotor::Conectado);
    assert_eq!(b.media(&m), Some(7.0));
}

#[test]
fn motor_desconectado_no_bloquea() {
    let mut b = Banco::nuevo();
    let [_, _, f, m] = b.recorrido();
    b.control.desconectar();
    b.umbral(&f, 6.0);
    b.paso();
    assert_eq!(b.sesion.estado_motor, EstadoMotor::Desconectado);
    // Se puede seguir editando; ningún resultado viejo se presenta como vigente.
    b.umbral(&f, 8.0);
    b.paso();
    assert!(matches!(
        b.sesion.estado(&b.doc, &m),
        EstadoPaso::Obsoleto(_) | EstadoPaso::SinMotor
    ));
    assert_eq!(b.media(&m), None);
    assert!(!b.sesion.calculando());
}

#[test]
fn codigo_desconocido_muestra_mensaje_generico() {
    let mut b = Banco::nuevo();
    let [_, d, _, _] = b.recorrido();
    let mut rara = String::new();
    // Fuera del guion del simulador → código desconocido.
    b.editar(|doc| {
        rara = doc
            .agregar(&d, Operacion::calcular("puntos", 3.0, "triple"))
            .unwrap();
    });
    b.paso();
    let fallo = b.sesion.fallo(&b.doc, &rara).expect("error");
    let mensaje = errores::traducir(&fallo.error, &b.doc);
    assert_eq!(mensaje.codigo, "SIMULADO_SIN_GUION");
    assert_eq!(mensaje.titulo, crate::textos::t("error.generico.titulo"));
}

#[test]
fn la_vista_previa_se_marca_obsoleta_tras_editar() {
    let mut b = Banco::nuevo();
    let [_, _, f, _] = b.recorrido();
    b.sesion.mostrar(Some((f.clone(), 0)));
    b.paso();
    b.control.manual(true);
    b.umbral(&f, 6.0);
    b.paso();
    let (_, vigente) = b.sesion.vista_de(&b.doc, &f).unwrap();
    assert!(!vigente);
    b.control.entregar_todo();
    b.sesion.recibir(&b.doc);
    let (vista, vigente) = b.sesion.vista_de(&b.doc, &f).unwrap();
    assert!(vigente);
    assert_eq!(vista.pagina.total, 2);
}

#[test]
fn cambiar_pagina_invalida_la_copia_hasta_recibir_las_filas() {
    let mut b = Banco::nuevo();
    let [_, _, f, _] = b.recorrido();
    b.sesion.mostrar(Some((f.clone(), 0)));
    b.paso();
    assert!(b.sesion.vista_de(&b.doc, &f).unwrap().1);
    b.sesion.mostrar(Some((f.clone(), 100)));
    assert!(!b.sesion.vista_de(&b.doc, &f).unwrap().1);
}
