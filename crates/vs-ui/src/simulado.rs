//! Motor simulado para pruebas y demostraciones de la interfaz.
//!
//! No calcula: responde con guiones escritos a mano a partir de los ejemplos
//! compartidos de `contract/` (result.json, error.json, la página de
//! README y scores.csv) y de los valores de la referencia R. Un segundo guion
//! cubre `ejemplos/aciertos.csv` (aceptación conjunta de la entrega A) con
//! literales comprobados en R: media 68/9, mediana 8 y, antes del filtro,
//! mediana 7 con 10 válidos. Cualquier petición fuera del guion devuelve un
//! error con código desconocido, lo que también ejercita el mensaje genérico
//! de la interfaz.
//!
//! Solo se compila en pruebas o en el ejemplo `demo` de vs-ui. Nunca forma
//! parte del binario de distribución.

#![allow(dead_code)]

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use vs_contract as c;

const RESULTADO: &str = include_str!("../../../contract/result.json");
const ERROR: &str = include_str!("../../../contract/error.json");

type Notificar = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Interno {
    /// Si es verdadero, las respuestas se retienen hasta `entregar`.
    manual: bool,
    retenidas: Vec<(c::JobId, Vec<c::EventKind>)>,
    salida: VecDeque<c::Event>,
    activos: HashSet<c::JobId>,
    vistos: HashSet<c::JobId>,
    /// Rechazar los próximos N envíos con QueueFull.
    rechazar: usize,
    desconectado: bool,
    /// Simula que la cancelación llega cuando el trabajo ya terminó.
    cancelacion_tardia: bool,
    pub enviados: Vec<(c::JobId, c::Command)>,
    pub cancelados: Vec<c::JobId>,
    retardo: Duration,
}

/// Mando compartido para que la prueba controle el simulador.
#[derive(Clone, Default)]
pub struct Control(Arc<Mutex<Interno>>);

impl Control {
    pub fn manual(&self, si: bool) {
        self.0.lock().unwrap().manual = si;
    }
    pub fn rechazar(&self, n: usize) {
        self.0.lock().unwrap().rechazar = n;
    }
    pub fn cancelacion_tardia(&self, si: bool) {
        self.0.lock().unwrap().cancelacion_tardia = si;
    }
    pub fn desconectar(&self) {
        self.0.lock().unwrap().desconectado = true;
    }
    pub fn retardo(&self, d: Duration) {
        self.0.lock().unwrap().retardo = d;
    }
    pub fn enviados(&self) -> Vec<(c::JobId, c::Command)> {
        self.0.lock().unwrap().enviados.clone()
    }
    pub fn cancelados(&self) -> Vec<c::JobId> {
        self.0.lock().unwrap().cancelados.clone()
    }
    pub fn retenidos(&self) -> Vec<c::JobId> {
        self.0
            .lock()
            .unwrap()
            .retenidas
            .iter()
            .map(|(id, _)| *id)
            .collect()
    }
    /// Trabajos aceptados que aún no emitieron terminal.
    pub fn activos(&self) -> usize {
        self.0.lock().unwrap().activos.len()
    }
    /// Entrega las respuestas retenidas en el orden indicado.
    pub fn entregar(&self, orden: &[c::JobId]) {
        let mut i = self.0.lock().unwrap();
        for id in orden {
            if let Some(pos) = i.retenidas.iter().position(|(j, _)| j == id) {
                let (job, eventos) = i.retenidas.remove(pos);
                for kind in eventos {
                    if es_terminal(&kind) {
                        i.activos.remove(&job);
                    }
                    i.salida.push_back(c::Event { job_id: job, kind });
                }
            }
        }
    }
    /// Entrega todo lo retenido, de lo más reciente a lo más antiguo.
    pub fn entregar_invertido(&self) {
        let mut ids = self.retenidos();
        ids.reverse();
        self.entregar(&ids);
    }
    pub fn entregar_todo(&self) {
        let ids = self.retenidos();
        self.entregar(&ids);
    }
}

pub struct Simulado {
    control: Control,
    notificar: Notificar,
}

impl Simulado {
    pub fn nuevo(notificar: Notificar) -> (Self, Control) {
        let control = Control::default();
        (
            Self {
                control: control.clone(),
                notificar,
            },
            control,
        )
    }

    /// Simulador con retardo realista para la demostración interactiva.
    pub fn demo(notificar: Notificar) -> Box<dyn c::Engine> {
        let (s, control) = Self::nuevo(notificar);
        control.retardo(Duration::from_millis(350));
        Box::new(s)
    }
}

fn es_terminal(kind: &c::EventKind) -> bool {
    !matches!(kind, c::EventKind::Progress { .. })
}

impl c::Engine for Simulado {
    fn submit(&mut self, job_id: c::JobId, command: c::Command) -> Result<(), c::EngineError> {
        let mut i = self.control.0.lock().unwrap();
        if i.desconectado {
            return Err(c::EngineError::Disconnected);
        }
        if i.rechazar > 0 {
            i.rechazar -= 1;
            return Err(c::EngineError::QueueFull);
        }
        if !i.vistos.insert(job_id) {
            return Err(c::EngineError::DuplicateJob);
        }
        i.enviados.push((job_id, command.clone()));
        i.activos.insert(job_id);
        let lento = matches!(&command, c::Command::Import { path } if path.ends_with("lento.csv"));
        let eventos = responder(&command);
        if i.manual || lento {
            i.retenidas.push((job_id, eventos));
            if lento && !i.manual {
                // Progreso indeterminado y luego parcial, sin terminal propio.
                i.salida.push_back(c::Event {
                    job_id,
                    kind: c::EventKind::Progress { fraction: None },
                });
                i.salida.push_back(c::Event {
                    job_id,
                    kind: c::EventKind::Progress {
                        fraction: Some(0.3),
                    },
                });
                drop(i);
                (self.notificar)();
            }
            return Ok(());
        }
        let retardo = i.retardo;
        if retardo.is_zero() {
            for kind in eventos {
                if es_terminal(&kind) {
                    i.activos.remove(&job_id);
                }
                i.salida.push_back(c::Event { job_id, kind });
            }
            drop(i);
            (self.notificar)();
        } else {
            i.retenidas.push((job_id, eventos));
            drop(i);
            let control = self.control.clone();
            let notificar = self.notificar.clone();
            thread::spawn(move || {
                thread::sleep(retardo);
                control.entregar(&[job_id]);
                notificar();
            });
        }
        Ok(())
    }

    fn cancel(&mut self, job_id: c::JobId) -> Result<(), c::EngineError> {
        let mut i = self.control.0.lock().unwrap();
        if i.desconectado {
            return Err(c::EngineError::Disconnected);
        }
        i.cancelados.push(job_id);
        if i.cancelacion_tardia {
            return Ok(());
        }
        // Idempotente: solo actúa si aún no emitió terminal.
        if let Some(pos) = i.retenidas.iter().position(|(j, _)| *j == job_id) {
            i.retenidas.remove(pos);
            i.activos.remove(&job_id);
            i.salida.push_back(c::Event {
                job_id,
                kind: c::EventKind::Cancelled,
            });
            drop(i);
            (self.notificar)();
        }
        Ok(())
    }

    fn try_recv(&mut self) -> Result<Option<c::Event>, c::EngineError> {
        let mut i = self.control.0.lock().unwrap();
        if let Some(e) = i.salida.pop_front() {
            return Ok(Some(e));
        }
        if i.desconectado {
            return Err(c::EngineError::Disconnected);
        }
        Ok(None)
    }
}

// ── Guion ───────────────────────────────────────────────────────────────

/// Filas de scores.csv: (id de fila, id, aciertos).
const FILAS: [(u64, f64, Option<f64>); 5] = [
    (1, 1.0, Some(1.0)),
    (2, 2.0, Some(2.0)),
    (3, 3.0, None),
    (4, 4.0, Some(3.0)),
    (5, 5.0, Some(4.0)),
];
/// Columna derivada `aciertos × 2`, copiada de la referencia R.
const PUNTOS: [Option<f64>; 5] = [Some(2.0), Some(4.0), None, Some(6.0), Some(8.0)];

/// Filas conservadas por `puntos ≥ umbral` según la referencia R.
fn conservadas(umbral: f64) -> Option<&'static [u64]> {
    match umbral {
        4.0 => Some(&[2, 4, 5]),
        6.0 => Some(&[4, 5]),
        10.0 => Some(&[]),
        _ => None,
    }
}

#[derive(Debug)]
enum Cadena {
    Fuente,
    Calcular { nombre: String },
    Filtrar { nombre: String, umbral: f64 },
    MediaFiltrada { umbral: f64 },
    MediaDirecta,
}

/// Reconoce la cadena del objetivo dentro del guion.
fn reconocer(peticion: &c::Request) -> Option<(Cadena, Vec<String>)> {
    let buscar = |id: &str| peticion.nodes.iter().find(|n| n.id == id);
    let mut cadena = Vec::new();
    let mut actual = buscar(&peticion.target);
    while let Some(n) = actual {
        cadena.push(n);
        let entrada = match &n.operation {
            c::Operation::Source { .. } => None,
            c::Operation::Survival { input, .. }
            | c::Operation::Test { input, .. }
            | c::Operation::Pair { input, .. }
            | c::Operation::Join { input, .. }
            | c::Operation::Rename { input, .. }
            | c::Operation::Shape { input, .. } => Some(input.as_str()),
            c::Operation::Derive { input, .. }
            | c::Operation::Filter { input, .. }
            | c::Operation::Summary { input, .. }
            | c::Operation::Mean { input, .. } => Some(input.as_str()),
        };
        actual = entrada.and_then(buscar);
    }
    cadena.reverse();
    let ids: Vec<String> = cadena.iter().map(|n| n.id.clone()).collect();
    let mut nombre = None;
    let mut umbral = None;
    for (i, n) in cadena.iter().enumerate() {
        match (&n.operation, i) {
            (c::Operation::Source { dataset }, 0) if dataset.starts_with("scores") => {}
            (
                c::Operation::Derive {
                    name,
                    expr:
                        c::Expression::Mul {
                            left: c::Operand::Column { column },
                            right: c::Operand::Number { number },
                        },
                    ..
                },
                1,
            ) if column == "aciertos" && *number == 2.0 => nombre = Some(name.clone()),
            (
                c::Operation::Filter {
                    expr:
                        c::Expression::Ge {
                            left: c::Operand::Column { column },
                            right: c::Operand::Number { number },
                        },
                    ..
                },
                2,
            ) if Some(column) == nombre.as_ref() => umbral = Some(*number),
            (c::Operation::Mean { column, .. }, _) if Some(column) == nombre.as_ref() => {}
            _ => return None,
        }
    }
    let ultima = cadena.last()?;
    let forma = match (&ultima.operation, nombre, umbral) {
        (c::Operation::Source { .. }, None, None) => Cadena::Fuente,
        (c::Operation::Derive { .. }, Some(nombre), None) => Cadena::Calcular { nombre },
        (c::Operation::Filter { .. }, Some(nombre), Some(umbral)) => {
            conservadas(umbral)?;
            Cadena::Filtrar { nombre, umbral }
        }
        (c::Operation::Mean { .. }, Some(_), Some(umbral)) => {
            conservadas(umbral)?;
            Cadena::MediaFiltrada { umbral }
        }
        (c::Operation::Mean { .. }, Some(_), None) => Cadena::MediaDirecta,
        _ => return None,
    };
    Some((forma, ids))
}

fn sin_guion(peticion: &c::Request) -> c::EventKind {
    c::EventKind::Failed(c::Failed {
        version: c::VERSION,
        revision: Some(peticion.revision),
        target: Some(peticion.target.clone()),
        status: c::ErrorStatus::Error,
        error: c::Diagnostic {
            node: Some(peticion.target.clone()),
            code: "SIMULADO_SIN_GUION".into(),
            field: None,
            details: serde_json::json!({}),
        },
    })
}

fn renombrar(step: &mut c::Step, id: &str) {
    match step {
        c::Step::Survival { id: i, .. }
        | c::Step::Test { id: i, .. }
        | c::Step::Pair { id: i, .. }
        | c::Step::Shaped { id: i, .. }
        | c::Step::Mean { id: i, .. }
        | c::Step::Filter { id: i, .. }
        | c::Step::Derive { id: i, .. }
        | c::Step::Model { id: i, .. }
        | c::Step::Summary { id: i, .. }
        | c::Step::Source { id: i, .. } => *i = id.to_owned(),
    }
}

fn evaluar(peticion: &c::Request) -> c::EventKind {
    if let Some(cadena) = aciertos::reconocer(peticion) {
        return aciertos::evaluar(peticion, &cadena);
    }
    let Some((forma, ids)) = reconocer(peticion) else {
        return sin_guion(peticion);
    };
    // Base: los pasos de result.json con los ids de esta petición.
    let ejemplo: c::Completed = serde_json::from_str(RESULTADO).expect("result.json");
    let mut fuente = ejemplo.steps[0].clone();
    let mut derivado = ejemplo.steps[1].clone();
    let filtro = |umbral: f64| match umbral {
        4.0 => ejemplo.steps[2].clone(),
        6.0 => c::Step::Filter {
            id: String::new(),
            rows: 2,
            excluded_false: 2,
            excluded_missing: 1,
        },
        _ => c::Step::Filter {
            id: String::new(),
            rows: 0,
            excluded_false: 4,
            excluded_missing: 1,
        },
    };
    let mut pasos = Vec::new();
    renombrar(&mut fuente, &ids[0]);
    pasos.push(fuente);
    if ids.len() > 1 {
        renombrar(&mut derivado, &ids[1]);
        pasos.push(derivado);
    }
    match forma {
        Cadena::Fuente | Cadena::Calcular { .. } => {}
        Cadena::Filtrar { umbral, .. } => {
            let mut f = filtro(umbral);
            renombrar(&mut f, &ids[2]);
            pasos.push(f);
        }
        Cadena::MediaFiltrada { umbral } => {
            if umbral == 10.0 {
                let mut fallo: c::Failed = serde_json::from_str(ERROR).expect("error.json");
                fallo.revision = Some(peticion.revision);
                fallo.target = Some(peticion.target.clone());
                fallo.error.node = Some(ids[3].clone());
                return c::EventKind::Failed(fallo);
            }
            let mut f = filtro(umbral);
            renombrar(&mut f, &ids[2]);
            pasos.push(f);
            let mut m = if umbral == 4.0 {
                ejemplo.steps[3].clone()
            } else {
                c::Step::Mean {
                    id: String::new(),
                    n: 2,
                    missing: 0,
                    sum: 14.0,
                    value: 7.0,
                }
            };
            renombrar(&mut m, &ids[3]);
            pasos.push(m);
        }
        Cadena::MediaDirecta => {
            pasos.push(c::Step::Mean {
                id: ids[2].clone(),
                n: 4,
                missing: 1,
                sum: 20.0,
                value: 5.0,
            });
        }
    }
    c::EventKind::Completed(c::Completed {
        version: c::VERSION,
        revision: peticion.revision,
        target: peticion.target.clone(),
        status: c::OkStatus::Ok,
        steps: pasos,
    })
}

fn previsualizar(peticion: &c::Request, offset: u64, limit: u16) -> c::EventKind {
    if limit == 0 || limit > 200 {
        return sin_guion(peticion);
    }
    if let Some(cadena) = aciertos::reconocer(peticion) {
        return aciertos::previsualizar(peticion, &cadena, offset, limit)
            .unwrap_or_else(|| sin_guion(peticion));
    }
    let Some((forma, _)) = reconocer(peticion) else {
        return sin_guion(peticion);
    };
    let (columnas, filas): (Vec<String>, Vec<c::Row>) = match forma {
        Cadena::Fuente => (
            vec!["id".into(), "aciertos".into()],
            FILAS
                .iter()
                .map(|(fila, id, a)| c::Row {
                    id: *fila,
                    cells: vec![Some(*id), *a],
                })
                .collect(),
        ),
        Cadena::Calcular { ref nombre } | Cadena::Filtrar { ref nombre, .. } => {
            let todas = FILAS.iter().zip(PUNTOS).map(|((fila, id, a), p)| c::Row {
                id: *fila,
                cells: vec![Some(*id), *a, p],
            });
            let filas = match &forma {
                Cadena::Filtrar { umbral, .. } => {
                    let keep = conservadas(*umbral).unwrap_or(&[]);
                    todas.filter(|r| keep.contains(&r.id)).collect()
                }
                _ => todas.collect(),
            };
            (vec!["id".into(), "aciertos".into(), nombre.clone()], filas)
        }
        _ => return sin_guion(peticion),
    };
    let total = filas.len() as u64;
    let rows = filas
        .into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .collect();
    c::EventKind::Page(c::Page {
        categories: Default::default(),
        revision: peticion.revision,
        node: peticion.target.clone(),
        total,
        columns: columnas,
        rows,
    })
}

fn responder(command: &c::Command) -> Vec<c::EventKind> {
    match command {
        c::Command::Prepare { .. }
        | c::Command::ImportRange { .. }
        | c::Command::Export { .. }
        | c::Command::Save { .. } => {
            vec![c::EventKind::Cancelled]
        }
        c::Command::Import { path } => {
            let nombre = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            let fallo = |code: &str, details| {
                c::EventKind::Failed(c::Failed {
                    version: c::VERSION,
                    revision: None,
                    target: None,
                    status: c::ErrorStatus::Error,
                    error: c::Diagnostic {
                        node: None,
                        code: code.into(),
                        field: None,
                        details,
                    },
                })
            };
            let evento = match nombre {
                "scores.csv" | "lento.csv" => c::EventKind::Imported(c::Imported {
                    project: None,
                    dataset: "scores".into(),
                    rows: 5,
                    columns: vec![
                        c::Column {
                            name: "id".into(),
                            kind: c::ColumnType::F64,
                            missing: 0,
                        },
                        c::Column {
                            name: "aciertos".into(),
                            kind: c::ColumnType::F64,
                            missing: 1,
                        },
                    ],
                }),
                "aciertos.csv" => c::EventKind::Imported(c::Imported {
                    project: None,
                    dataset: "aciertos".into(),
                    rows: 12,
                    columns: ["id", "horas_estudio", "aciertos"]
                        .iter()
                        .zip([0, 0, 2])
                        .map(|(n, m)| c::Column {
                            name: (*n).into(),
                            kind: c::ColumnType::F64,
                            missing: m,
                        })
                        .collect(),
                }),
                "roto.csv" => fallo(
                    "INVALID_CSV",
                    serde_json::json!({"row": 4, "column": "aciertos"}),
                ),
                _ => fallo("SOURCE_UNAVAILABLE", serde_json::json!({})),
            };
            vec![
                c::EventKind::Progress {
                    fraction: Some(1.0),
                },
                evento,
            ]
        }
        c::Command::Evaluate(peticion) => vec![evaluar(peticion)],
        c::Command::Preview {
            request,
            offset,
            limit,
        } => vec![previsualizar(request, *offset, *limit)],
    }
}

// ── Guion de ejemplos/aciertos.csv ──────────────────────────────────────

mod aciertos {
    use super::*;

    /// (fila, id, horas_estudio, aciertos) copiadas de ejemplos/aciertos.csv.
    const FILAS: [(u64, f64, f64, Option<f64>); 12] = [
        (1, 1.0, 1.0, Some(1.0)),
        (2, 2.0, 2.0, Some(2.0)),
        (3, 3.0, 2.5, None),
        (4, 4.0, 3.0, Some(3.0)),
        (5, 5.0, 4.0, Some(4.0)),
        (6, 6.0, 1.5, Some(2.0)),
        (7, 7.0, 5.0, Some(5.0)),
        (8, 8.0, 6.0, Some(6.0)),
        (9, 9.0, 3.5, Some(3.0)),
        (10, 10.0, 2.0, None),
        (11, 11.0, 4.5, Some(4.0)),
        (12, 12.0, 5.5, Some(5.0)),
    ];
    /// `aciertos × 2` según R.
    const PUNTOS: [Option<f64>; 12] = [
        Some(2.0),
        Some(4.0),
        None,
        Some(6.0),
        Some(8.0),
        Some(4.0),
        Some(10.0),
        Some(12.0),
        Some(6.0),
        None,
        Some(8.0),
        Some(10.0),
    ];
    /// Filas que conserva `puntos ≥ 4` según R.
    const CONSERVADAS_4: [u64; 9] = [2, 4, 5, 6, 7, 8, 9, 11, 12];

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum Final {
        Tabla,
        Media,
        Mediana,
    }

    #[derive(Debug)]
    pub struct Cadena {
        pub ids: Vec<String>,
        pub nombre: Option<String>,
        pub umbral: Option<f64>,
        pub final_: Final,
    }

    pub fn reconocer(peticion: &c::Request) -> Option<Cadena> {
        let buscar = |id: &str| peticion.nodes.iter().find(|n| n.id == id);
        let mut cadena = Vec::new();
        let mut actual = buscar(&peticion.target);
        while let Some(n) = actual {
            cadena.push(n);
            let entrada = match &n.operation {
                c::Operation::Source { .. } => None,
                c::Operation::Survival { input, .. }
                | c::Operation::Test { input, .. }
                | c::Operation::Pair { input, .. }
                | c::Operation::Join { input, .. }
                | c::Operation::Rename { input, .. }
                | c::Operation::Shape { input, .. } => Some(input.as_str()),
                c::Operation::Derive { input, .. }
                | c::Operation::Filter { input, .. }
                | c::Operation::Summary { input, .. }
                | c::Operation::Mean { input, .. } => Some(input.as_str()),
            };
            actual = entrada.and_then(buscar);
        }
        cadena.reverse();
        let mut nombre: Option<String> = None;
        let mut umbral = None;
        let mut final_ = Final::Tabla;
        for (i, n) in cadena.iter().enumerate() {
            match &n.operation {
                c::Operation::Source { dataset } if i == 0 && dataset.starts_with("aciertos") => {}
                c::Operation::Derive {
                    name,
                    expr:
                        c::Expression::Mul {
                            left: c::Operand::Column { column },
                            right: c::Operand::Number { number },
                        },
                    ..
                } if i == 1 && column == "aciertos" && *number == 2.0 => {
                    nombre = Some(name.clone())
                }
                c::Operation::Filter {
                    expr:
                        c::Expression::Ge {
                            left: c::Operand::Column { column },
                            right: c::Operand::Number { number },
                        },
                    ..
                } if i == 2
                    && Some(column) == nombre.as_ref()
                    && (*number == 4.0 || *number == 20.0) =>
                {
                    umbral = Some(*number)
                }
                c::Operation::Mean { column, .. } if Some(column) == nombre.as_ref() => {
                    final_ = Final::Media
                }
                c::Operation::Summary {
                    column,
                    statistic: c::Statistic::Median,
                    ..
                } if Some(column) == nombre.as_ref() => final_ = Final::Mediana,
                _ => return None,
            }
        }
        if cadena.is_empty() || (final_ != Final::Tabla && nombre.is_none()) {
            return None;
        }
        Some(Cadena {
            ids: cadena.iter().map(|n| n.id.clone()).collect(),
            nombre,
            umbral,
            final_,
        })
    }

    pub fn evaluar(peticion: &c::Request, k: &Cadena) -> c::EventKind {
        let mut pasos = vec![c::Step::Source {
            id: k.ids[0].clone(),
            rows: 12,
        }];
        if k.nombre.is_some() {
            pasos.push(c::Step::Derive {
                id: k.ids[1].clone(),
                rows: 12,
                missing_output: 2,
            });
        }
        if let Some(u) = k.umbral {
            pasos.push(if u == 4.0 {
                c::Step::Filter {
                    id: k.ids[2].clone(),
                    rows: 9,
                    excluded_false: 1,
                    excluded_missing: 2,
                }
            } else {
                c::Step::Filter {
                    id: k.ids[2].clone(),
                    rows: 0,
                    excluded_false: 10,
                    excluded_missing: 2,
                }
            });
        }
        let ultimo = k.ids.last().cloned().unwrap_or_default();
        if k.final_ != Final::Tabla && k.umbral == Some(20.0) {
            return c::EventKind::Failed(c::Failed {
                version: c::VERSION,
                revision: Some(peticion.revision),
                target: Some(peticion.target.clone()),
                status: c::ErrorStatus::Error,
                error: c::Diagnostic {
                    node: Some(ultimo),
                    code: "NO_VALID_VALUES".into(),
                    field: Some("column".into()),
                    details: serde_json::json!({"rows": 0, "missing": 0}),
                },
            });
        }
        let filtrado = k.umbral.is_some();
        match k.final_ {
            Final::Tabla => {}
            // Antes del filtro: 10 válidos, suma 70 y media 7 (R).
            Final::Media => pasos.push(c::Step::Mean {
                id: ultimo,
                n: if filtrado { 9 } else { 10 },
                missing: if filtrado { 0 } else { 2 },
                sum: if filtrado { 68.0 } else { 70.0 },
                value: if filtrado { 68.0 / 9.0 } else { 7.0 },
            }),
            Final::Mediana => {
                // Ordenados tras el filtro: 4 4 6 6 8 8 10 10 12 → posición 5.
                // Sin filtro: 2 4 4 6 6 8 8 10 10 12 → posiciones 5 y 6.
                let (n, missing, valor, punto) = if filtrado {
                    (9, 0, 8.0, (5, 5, 8.0, 8.0, 0.0))
                } else {
                    (10, 2, 7.0, (5, 6, 6.0, 8.0, 0.5))
                };
                pasos.push(c::Step::Summary {
                    id: ultimo,
                    n,
                    missing,
                    statistic: c::Statistic::Median,
                    output: c::SummaryOutput::Scalar { value: valor },
                    explanation: c::Explanation::Type7 {
                        points: vec![c::OrderPoint {
                            lower_position: punto.0,
                            upper_position: punto.1,
                            lower_value: punto.2,
                            upper_value: punto.3,
                            weight: punto.4,
                        }],
                    },
                });
            }
        }
        c::EventKind::Completed(c::Completed {
            version: c::VERSION,
            revision: peticion.revision,
            target: peticion.target.clone(),
            status: c::OkStatus::Ok,
            steps: pasos,
        })
    }

    pub fn previsualizar(
        peticion: &c::Request,
        k: &Cadena,
        offset: u64,
        limit: u16,
    ) -> Option<c::EventKind> {
        if k.final_ != Final::Tabla {
            return None;
        }
        let mut columnas: Vec<String> =
            vec!["id".into(), "horas_estudio".into(), "aciertos".into()];
        if let Some(n) = &k.nombre {
            columnas.push(n.clone());
        }
        let filas: Vec<c::Row> = FILAS
            .iter()
            .zip(PUNTOS)
            .filter(|((fila, ..), _)| match k.umbral {
                Some(4.0) => CONSERVADAS_4.contains(fila),
                Some(_) => false,
                None => true,
            })
            .map(|((fila, id, horas, a), p)| {
                let mut cells = vec![Some(*id), Some(*horas), *a];
                if k.nombre.is_some() {
                    cells.push(p);
                }
                c::Row { id: *fila, cells }
            })
            .collect();
        let total = filas.len() as u64;
        Some(c::EventKind::Page(c::Page {
            categories: Default::default(),
            revision: peticion.revision,
            node: peticion.target.clone(),
            total,
            columns: columnas,
            rows: filas
                .into_iter()
                .skip(offset as usize)
                .take(limit as usize)
                .collect(),
        }))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use vs_contract::Engine;

    fn motor() -> (Simulado, Control) {
        Simulado::nuevo(Arc::new(|| {}))
    }

    #[test]
    fn el_guion_reproduce_los_ejemplos_del_contrato() {
        let (mut m, _) = motor();
        let request: c::Request =
            serde_json::from_str(include_str!("../../../contract/request.json")).unwrap();
        m.submit(1, c::Command::Evaluate(request.clone())).unwrap();
        let esperado: c::Completed = serde_json::from_str(RESULTADO).unwrap();
        assert_eq!(
            m.try_recv().unwrap().unwrap().kind,
            c::EventKind::Completed(esperado)
        );

        // Umbral 10 y revisión 2 → error.json.
        let mut diez = request.clone();
        diez.revision = 2;
        for n in &mut diez.nodes {
            if let c::Operation::Filter {
                expr: c::Expression::Ge { right, .. },
                ..
            } = &mut n.operation
            {
                *right = c::Operand::Number { number: 10.0 };
            }
        }
        m.submit(2, c::Command::Evaluate(diez)).unwrap();
        let error: c::Failed = serde_json::from_str(ERROR).unwrap();
        assert_eq!(
            m.try_recv().unwrap().unwrap().kind,
            c::EventKind::Failed(error)
        );

        // Página del README: f, offset 0, limit 2.
        let mut f = request;
        f.target = "f".into();
        m.submit(
            3,
            c::Command::Preview {
                request: f,
                offset: 0,
                limit: 2,
            },
        )
        .unwrap();
        let c::EventKind::Page(p) = m.try_recv().unwrap().unwrap().kind else {
            panic!()
        };
        assert_eq!(p.total, 3);
        assert_eq!(p.columns, ["id", "aciertos", "puntos"]);
        assert_eq!(
            p.rows[0],
            c::Row {
                id: 2,
                cells: vec![Some(2.0), Some(2.0), Some(4.0)]
            }
        );
        assert_eq!(
            p.rows[1],
            c::Row {
                id: 4,
                cells: vec![Some(4.0), Some(3.0), Some(6.0)]
            }
        );
    }

    #[test]
    fn cancelacion_idempotente_y_un_solo_terminal() {
        let (mut m, control) = motor();
        control.manual(true);
        m.submit(
            1,
            c::Command::Import {
                path: "scores.csv".into(),
            },
        )
        .unwrap();
        m.cancel(1).unwrap();
        m.cancel(1).unwrap();
        control.entregar_todo();
        assert_eq!(m.try_recv().unwrap().unwrap().kind, c::EventKind::Cancelled);
        assert_eq!(m.try_recv().unwrap(), None);
        assert_eq!(control.activos(), 0);
        assert_eq!(
            m.submit(1, c::Command::Import { path: "x".into() }),
            Err(c::EngineError::DuplicateJob)
        );
    }
}
