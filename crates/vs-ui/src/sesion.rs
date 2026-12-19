//! Comunicación con el motor: envío de trabajos, descarte de respuestas
//! obsoletas y estado de cada paso. Sin dependencias gráficas.
//!
//! Reglas:
//! - Cada edición incrementa `revision`. Los trabajos de revisiones anteriores
//!   se cancelan y sus eventos se descartan aunque terminen bien.
//! - Un trabajo sustituido (otra vista previa, otra importación) se cancela y
//!   sus eventos se descartan.
//! - Un resultado solo se presenta como vigente si el subgrafo que lo produjo
//!   coincide con el actual del paso.

use crate::documento::{Documento, PasoId};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use vs_contract as c;

/// Espera tras una edición antes de enviar, para agrupar cambios rápidos.
pub const AGRUPAR: Duration = Duration::from_millis(150);
/// Filas por página de vista previa (el contrato admite 1–200).
pub const FILAS_POR_PAGINA: u16 = 100;

#[derive(Debug, Clone, PartialEq)]
enum Proposito {
    Guardar,
    Importar {
        ruta: PathBuf,
    },
    /// Ejemplos de las columnas importadas para confirmar la inferencia.
    Ejemplos,
    Evaluar {
        objetivo: PasoId,
    },
    Vista {
        objetivo: PasoId,
        offset: u64,
    },
}

#[derive(Debug, Clone)]
struct Trabajo {
    proposito: Proposito,
    revision: Option<u64>,
    peticion: Option<c::Request>,
    progreso: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Resultado {
    Ok(c::Completed),
    Error(c::Failed),
    Cancelado,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Evaluacion {
    pub revision: u64,
    pub peticion: c::Request,
    pub resultado: Resultado,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vista {
    pub peticion: c::Request,
    pub offset: u64,
    pub pagina: c::Page,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Importacion {
    Inactiva,
    EnCurso {
        ruta: PathBuf,
        progreso: Option<f32>,
    },
    /// Datos leídos, pendientes de confirmar por la persona.
    Revisar {
        ruta: PathBuf,
        importado: c::Imported,
        ejemplos: Option<c::Page>,
    },
    Error {
        ruta: PathBuf,
        fallo: c::Failed,
    },
    Cancelada {
        ruta: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoMotor {
    Conectado,
    /// Cola llena: se reintentará automáticamente.
    Saturado,
    Desconectado,
}

/// Estado visible de un paso. Siempre se presenta con texto e icono.
#[derive(Debug, Clone, PartialEq)]
pub enum EstadoPaso {
    /// Sin resultado y sin trabajo en curso.
    Pendiente,
    /// Hay un trabajo en curso que lo incluye. Puede haber un resultado anterior.
    Ejecutando {
        anterior: Option<c::Step>,
    },
    Vigente(c::Step),
    /// El resultado corresponde a otra versión del análisis.
    Obsoleto(c::Step),
    Cancelado,
    /// Falló este paso.
    Error(c::Failed),
    /// Falló un paso anterior del que depende.
    Bloqueado {
        causa: PasoId,
    },
    SinMotor,
}

impl EstadoPaso {
    pub fn clave(&self) -> &'static str {
        match self {
            EstadoPaso::Pendiente => "estado.pendiente",
            EstadoPaso::Ejecutando { .. } => "estado.ejecutando",
            EstadoPaso::Vigente(_) => "estado.vigente",
            EstadoPaso::Obsoleto(_) => "estado.obsoleto",
            EstadoPaso::Cancelado => "estado.cancelado",
            EstadoPaso::Error(_) => "estado.error",
            EstadoPaso::Bloqueado { .. } => "estado.bloqueado",
            EstadoPaso::SinMotor => "estado.sin_motor",
        }
    }
}

pub fn id_paso(step: &c::Step) -> &str {
    match step {
        c::Step::Survival { id, .. }
        | c::Step::Test { id, .. }
        | c::Step::Pair { id, .. }
        | c::Step::Shaped { id, .. }
        | c::Step::Mean { id, .. }
        | c::Step::Filter { id, .. }
        | c::Step::Derive { id, .. }
        | c::Step::Model { id, .. }
        | c::Step::Summary { id, .. }
        | c::Step::Source { id, .. } => id,
    }
}

/// Filas de salida de un paso de tabla.
pub fn filas_paso(step: &c::Step) -> Option<u64> {
    match step {
        c::Step::Shaped { rows, .. }
        | c::Step::Filter { rows, .. }
        | c::Step::Derive { rows, .. }
        | c::Step::Model { rows, .. }
        | c::Step::Source { rows, .. } => Some(*rows),
        c::Step::Survival { .. }
        | c::Step::Test { .. }
        | c::Step::Pair { .. }
        | c::Step::Mean { .. }
        | c::Step::Summary { .. } => None,
    }
}

pub struct Sesion {
    motor: Box<dyn c::Engine>,
    pub estado_motor: EstadoMotor,
    siguiente_trabajo: c::JobId,
    revision: u64,
    activos: HashMap<c::JobId, Trabajo>,
    /// Comandos rechazados por cola llena, pendientes de reenvío.
    en_espera: VecDeque<(c::JobId, c::Command, Trabajo)>,
    /// Última evaluación aceptada por objetivo.
    evaluaciones: HashMap<PasoId, Evaluacion>,
    pub vista: Option<Vista>,
    pub importacion: Importacion,
    envio_programado: Option<Instant>,
    vista_deseada: Option<(PasoId, u64)>,
    /// Eventos descartados por obsoletos (diagnóstico y pruebas).
    pub descartados: u64,
    pub guardado: Option<bool>,
    /// Espera para agrupar ediciones rápidas.
    pub agrupar: Duration,
}

impl Sesion {
    pub fn nueva(motor: Box<dyn c::Engine>) -> Self {
        Self {
            motor,
            estado_motor: EstadoMotor::Conectado,
            siguiente_trabajo: 1,
            revision: 0,
            activos: HashMap::new(),
            en_espera: VecDeque::new(),
            evaluaciones: HashMap::new(),
            vista: None,
            importacion: Importacion::Inactiva,
            envio_programado: None,
            vista_deseada: None,
            descartados: 0,
            guardado: None,
            agrupar: AGRUPAR,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn ocupada(&self) -> bool {
        !self.activos.is_empty() || !self.en_espera.is_empty() || self.envio_programado.is_some()
    }

    pub fn calculando(&self) -> bool {
        self.envio_programado.is_some()
            || self
                .activos
                .values()
                .chain(self.en_espera.iter().map(|(_, _, t)| t))
                .any(|t| {
                    matches!(
                        t.proposito,
                        Proposito::Evaluar { .. } | Proposito::Vista { .. }
                    )
                })
    }

    /// Progreso medio conocido de las evaluaciones en curso.
    pub fn progreso(&self) -> Option<f32> {
        let valores: Vec<f32> = self
            .activos
            .values()
            .filter(|t| matches!(t.proposito, Proposito::Evaluar { .. }))
            .filter_map(|t| t.progreso)
            .collect();
        (!valores.is_empty()).then(|| valores.iter().sum::<f32>() / valores.len() as f32)
    }

    fn nuevo_trabajo(&mut self) -> c::JobId {
        let id = self.siguiente_trabajo;
        self.siguiente_trabajo += 1;
        id
    }

    fn enviar(&mut self, command: c::Command, trabajo: Trabajo) -> Option<c::JobId> {
        if self.estado_motor == EstadoMotor::Desconectado {
            return None;
        }
        let mut id = self.nuevo_trabajo();
        loop {
            match self.motor.submit(id, command.clone()) {
                Ok(()) => {
                    self.activos.insert(id, trabajo);
                    if self.en_espera.is_empty() {
                        self.estado_motor = EstadoMotor::Conectado;
                    }
                    return Some(id);
                }
                Err(c::EngineError::QueueFull) => {
                    self.estado_motor = EstadoMotor::Saturado;
                    self.en_espera.push_back((id, command, trabajo));
                    return Some(id);
                }
                Err(c::EngineError::Disconnected) => {
                    self.desconectado();
                    return None;
                }
                Err(c::EngineError::DuplicateJob) => id = self.nuevo_trabajo(),
            }
        }
    }

    fn reenviar_en_espera(&mut self) {
        while let Some((id, command, trabajo)) = self.en_espera.pop_front() {
            match self.motor.submit(id, command.clone()) {
                Ok(()) => {
                    self.activos.insert(id, trabajo);
                }
                Err(c::EngineError::QueueFull) => {
                    self.en_espera.push_front((id, command, trabajo));
                    return;
                }
                Err(c::EngineError::Disconnected) => {
                    self.desconectado();
                    return;
                }
                Err(c::EngineError::DuplicateJob) => {
                    let nuevo = self.nuevo_trabajo();
                    self.en_espera.push_front((nuevo, command, trabajo));
                }
            }
        }
        if self.estado_motor == EstadoMotor::Saturado {
            self.estado_motor = EstadoMotor::Conectado;
        }
    }

    fn desconectado(&mut self) {
        self.estado_motor = EstadoMotor::Desconectado;
        if self
            .activos
            .values()
            .any(|t| matches!(t.proposito, Proposito::Guardar))
            || self
                .en_espera
                .iter()
                .any(|(_, _, t)| matches!(t.proposito, Proposito::Guardar))
        {
            self.guardado = Some(false);
        }
        self.activos.clear();
        self.en_espera.clear();
        self.envio_programado = None;
        if let Importacion::EnCurso { ruta, .. } = &self.importacion {
            self.importacion = Importacion::Cancelada { ruta: ruta.clone() };
        }
    }

    fn cancelar_donde(&mut self, criterio: impl Fn(&Proposito) -> bool) {
        let ids: Vec<c::JobId> = self
            .activos
            .iter()
            .filter(|(_, t)| criterio(&t.proposito))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            self.activos.remove(&id);
            if self.motor.cancel(id) == Err(c::EngineError::Disconnected) {
                self.desconectado();
                return;
            }
        }
        self.en_espera.retain(|(_, _, t)| !criterio(&t.proposito));
    }

    // ── Importación ─────────────────────────────────────────────────────

    pub fn guardar(&mut self, dataset: String, path: PathBuf, header: String) -> bool {
        self.escribir(c::Command::Save {
            dataset,
            path,
            header,
        })
    }
    pub fn exportar(&mut self, doc: &Documento, id: &str, path: PathBuf) -> bool {
        doc.peticion(id, self.revision)
            .is_some_and(|request| self.escribir(c::Command::Export { request, path }))
    }
    fn escribir(&mut self, command: c::Command) -> bool {
        self.enviar(
            command,
            Trabajo {
                proposito: Proposito::Guardar,
                revision: None,
                peticion: None,
                progreso: None,
            },
        )
        .is_some()
    }

    pub fn importar(&mut self, ruta: PathBuf) {
        self.importar_comando(ruta.clone(), c::Command::Import { path: ruta });
    }
    pub fn importar_rango(&mut self, ruta: PathBuf, csv: Vec<u8>) {
        self.importar_comando(ruta.clone(), c::Command::ImportRange { path: ruta, csv });
    }
    pub(crate) fn importar_comando(&mut self, ruta: PathBuf, comando: c::Command) {
        self.cancelar_donde(|p| matches!(p, Proposito::Importar { .. } | Proposito::Ejemplos));
        let enviado = self.enviar(
            comando,
            Trabajo {
                proposito: Proposito::Importar { ruta: ruta.clone() },
                revision: None,
                peticion: None,
                progreso: None,
            },
        );
        self.importacion = if enviado.is_some() {
            Importacion::EnCurso {
                ruta,
                progreso: None,
            }
        } else {
            Importacion::Cancelada { ruta }
        };
    }

    pub fn cancelar_importacion(&mut self) {
        self.cancelar_donde(|p| matches!(p, Proposito::Importar { .. } | Proposito::Ejemplos));
        if let Importacion::EnCurso { ruta, .. } = &self.importacion {
            self.importacion = Importacion::Cancelada { ruta: ruta.clone() };
        }
    }

    /// La persona acepta la inferencia: devuelve lo importado para el documento.
    pub fn confirmar_importacion(&mut self) -> Option<(PathBuf, c::Imported)> {
        if let Importacion::Revisar { .. } = self.importacion {
            self.cancelar_donde(|p| matches!(p, Proposito::Ejemplos));
            if let Importacion::Revisar {
                ruta, importado, ..
            } = std::mem::replace(&mut self.importacion, Importacion::Inactiva)
            {
                return Some((ruta, importado));
            }
        }
        None
    }

    pub fn descartar_importacion(&mut self) {
        self.cancelar_donde(|p| matches!(p, Proposito::Importar { .. } | Proposito::Ejemplos));
        self.importacion = Importacion::Inactiva;
    }

    fn pedir_ejemplos(&mut self, importado: &c::Imported) {
        let peticion = c::Request {
            version: c::VERSION,
            revision: 0,
            target: "ejemplos".into(),
            nodes: vec![c::Node {
                id: "ejemplos".into(),
                operation: c::Operation::Source {
                    dataset: importado.dataset.clone(),
                },
            }],
        };
        self.enviar(
            c::Command::Preview {
                request: peticion,
                offset: 0,
                limit: 5,
            },
            Trabajo {
                proposito: Proposito::Ejemplos,
                revision: None,
                peticion: None,
                progreso: None,
            },
        );
    }

    // ── Evaluación ──────────────────────────────────────────────────────

    /// Notifica una edición del documento. Cancela lo obsoleto y programa el envío.
    pub fn documento_cambiado(&mut self, ahora: Instant) {
        self.revision += 1;
        self.cancelar_donde(|p| matches!(p, Proposito::Evaluar { .. } | Proposito::Vista { .. }));
        if self.estado_motor != EstadoMotor::Desconectado {
            self.envio_programado = Some(ahora + self.agrupar);
        }
    }

    /// Fija qué tabla mostrar en la vista previa.
    pub fn mostrar(&mut self, objetivo: Option<(PasoId, u64)>) {
        self.vista_deseada = objetivo;
    }

    /// Cancela todos los cálculos en curso. Los pasos quedan como cancelados.
    pub fn cancelar_calculos(&mut self, doc: &Documento) {
        let revision = self.revision;
        let objetivos: Vec<(PasoId, Option<c::Request>)> = self
            .activos
            .values()
            .chain(self.en_espera.iter().map(|(_, _, t)| t))
            .filter_map(|t| match &t.proposito {
                Proposito::Evaluar { objetivo } => Some((objetivo.clone(), t.peticion.clone())),
                _ => None,
            })
            .collect();
        self.cancelar_donde(|p| matches!(p, Proposito::Evaluar { .. } | Proposito::Vista { .. }));
        let programado = self.envio_programado.take().is_some();
        let mut marcar = objetivos;
        if programado {
            marcar.extend(doc.hojas().into_iter().map(|h| {
                let peticion = doc.peticion(&h, revision);
                (h, peticion)
            }));
        }
        for (objetivo, peticion) in marcar {
            if let Some(peticion) = peticion {
                self.evaluaciones.insert(
                    objetivo,
                    Evaluacion {
                        revision,
                        peticion,
                        resultado: Resultado::Cancelado,
                    },
                );
            }
        }
    }

    /// Reenvía la evaluación de la revisión actual (tras cancelar o fallar).
    pub fn reintentar(&mut self, ahora: Instant) {
        self.envio_programado = Some(ahora);
    }

    fn evaluar(&mut self, doc: &Documento, objetivo: &str) {
        let Some(peticion) = doc.peticion(objetivo, self.revision) else {
            return;
        };
        let objetivo = objetivo.to_owned();
        self.cancelar_donde(|p| matches!(p, Proposito::Evaluar { objetivo: o } if *o == objetivo));
        self.enviar(
            c::Command::Evaluate(peticion.clone()),
            Trabajo {
                proposito: Proposito::Evaluar { objetivo },
                revision: Some(self.revision),
                peticion: Some(peticion),
                progreso: None,
            },
        );
    }

    fn pedir_vista(&mut self, doc: &Documento, objetivo: &str, offset: u64) {
        let Some(peticion) = doc.peticion(objetivo, self.revision) else {
            return;
        };
        self.cancelar_donde(|p| matches!(p, Proposito::Vista { .. }));
        self.enviar(
            c::Command::Preview {
                request: peticion.clone(),
                offset,
                limit: FILAS_POR_PAGINA,
            },
            Trabajo {
                proposito: Proposito::Vista {
                    objetivo: objetivo.to_owned(),
                    offset,
                },
                revision: Some(self.revision),
                peticion: Some(peticion),
                progreso: None,
            },
        );
    }

    /// Avanza el reloj: envía lo programado, reintenta la cola y pide la vista.
    pub fn tick(&mut self, ahora: Instant, doc: &Documento) {
        if self.estado_motor == EstadoMotor::Desconectado {
            return;
        }
        self.reenviar_en_espera();
        if self.envio_programado.is_some_and(|t| ahora >= t) {
            self.envio_programado = None;
            for hoja in doc.hojas() {
                self.evaluar(doc, &hoja);
            }
        }
        if self.envio_programado.is_none() {
            self.actualizar_vista(doc);
        }
    }

    fn actualizar_vista(&mut self, doc: &Documento) {
        let Some((objetivo, offset)) = self.vista_deseada.clone() else {
            return;
        };
        let Some(actual) = doc.subgrafo(&objetivo) else {
            return;
        };
        let vigente = self.vista.as_ref().is_some_and(|v| {
            v.peticion.target == objetivo && v.offset == offset && v.peticion.nodes == actual
        });
        let en_curso = self
            .activos
            .values()
            .chain(self.en_espera.iter().map(|(_, _, t)| t))
            .any(|t| {
                t.proposito
                    == Proposito::Vista {
                        objetivo: objetivo.clone(),
                        offset,
                    }
                    && t.revision == Some(self.revision)
            });
        if !vigente && !en_curso {
            self.pedir_vista(doc, &objetivo, offset);
        }
    }

    /// Recoge eventos del motor. Devuelve `true` si cambió algo visible.
    pub fn recibir(&mut self, doc: &Documento) -> bool {
        let mut cambios = false;
        loop {
            match self.motor.try_recv() {
                Ok(Some(evento)) => cambios |= self.aplicar(evento, doc),
                Ok(None) => break,
                Err(c::EngineError::Disconnected) => {
                    self.desconectado();
                    cambios = true;
                    break;
                }
                Err(_) => break,
            }
        }
        cambios
    }

    fn aplicar(&mut self, evento: c::Event, doc: &Documento) -> bool {
        let c::Event { job_id, kind } = evento;
        if let c::EventKind::Progress { fraction } = kind {
            let Some(trabajo) = self.activos.get_mut(&job_id) else {
                self.descartados += 1;
                return false;
            };
            trabajo.progreso = fraction;
            if let (Proposito::Importar { .. }, Importacion::EnCurso { progreso, .. }) =
                (&trabajo.proposito, &mut self.importacion)
            {
                *progreso = fraction;
            }
            return true;
        }
        // Evento terminal: el trabajo deja de estar activo.
        let Some(trabajo) = self.activos.remove(&job_id) else {
            self.descartados += 1;
            return false;
        };
        if trabajo.revision.is_some_and(|r| r != self.revision) {
            self.descartados += 1;
            return false;
        }
        match (trabajo.proposito, kind) {
            (Proposito::Guardar, evento) => {
                self.guardado = Some(matches!(evento, c::EventKind::Saved))
            }
            (Proposito::Importar { ruta }, c::EventKind::Imported(importado)) => {
                if !crate::excel::admite(&ruta) {
                    self.pedir_ejemplos(&importado);
                }
                self.importacion = Importacion::Revisar {
                    ruta,
                    importado,
                    ejemplos: None,
                };
            }
            (Proposito::Importar { ruta }, c::EventKind::Failed(fallo)) => {
                self.importacion = Importacion::Error { ruta, fallo };
            }
            (Proposito::Importar { ruta }, c::EventKind::Cancelled) => {
                self.importacion = Importacion::Cancelada { ruta };
            }
            (Proposito::Ejemplos, c::EventKind::Page(pagina)) => {
                if let Importacion::Revisar { ejemplos, .. } = &mut self.importacion {
                    *ejemplos = Some(pagina);
                }
            }
            (Proposito::Evaluar { objetivo }, kind) => {
                let peticion = trabajo.peticion.expect("evaluar siempre lleva petición");
                let resultado = match kind {
                    c::EventKind::Completed(ok) if ok.revision == self.revision => {
                        Resultado::Ok(ok)
                    }
                    c::EventKind::Failed(fallo)
                        if fallo.revision.is_none_or(|r| r == self.revision) =>
                    {
                        Resultado::Error(fallo)
                    }
                    c::EventKind::Cancelled => Resultado::Cancelado,
                    _ => {
                        self.descartados += 1;
                        return false;
                    }
                };
                let causa = match &resultado {
                    Resultado::Error(f) => f.error.node.clone(),
                    _ => None,
                };
                self.evaluaciones.insert(
                    objetivo,
                    Evaluacion {
                        revision: self.revision,
                        peticion,
                        resultado,
                    },
                );
                // Para situar el fallo, evaluar la entrada del paso que falló.
                if let Some(entrada) = causa
                    .and_then(|n| doc.paso(&n)?.entrada.clone())
                    .filter(|e| !self.cubierto(e))
                {
                    self.evaluar(doc, &entrada);
                }
            }
            (Proposito::Vista { offset, .. }, c::EventKind::Page(pagina)) => {
                if pagina.revision == self.revision {
                    self.vista = Some(Vista {
                        peticion: trabajo.peticion.expect("vista siempre lleva petición"),
                        offset,
                        pagina,
                    });
                } else {
                    self.descartados += 1;
                    return false;
                }
            }
            (Proposito::Vista { .. }, c::EventKind::Failed(_) | c::EventKind::Cancelled) => {}
            _ => {
                self.descartados += 1;
                return false;
            }
        }
        true
    }

    /// ¿Hay ya en la revisión actual una evaluación o trabajo que incluya `id`?
    fn cubierto(&self, id: &str) -> bool {
        let incluye = |p: &c::Request| p.nodes.iter().any(|n| n.id == id);
        self.evaluaciones.values().any(|e| {
            e.revision == self.revision
                && incluye(&e.peticion)
                && matches!(e.resultado, Resultado::Ok(_))
        }) || self.activos.values().any(|t| {
            t.revision == Some(self.revision)
                && matches!(t.proposito, Proposito::Evaluar { .. })
                && t.peticion.as_ref().is_some_and(incluye)
        })
    }

    /// Estado presentado para el paso `id`.
    pub fn estado(&self, doc: &Documento, id: &str) -> EstadoPaso {
        let actual = doc.subgrafo(id);
        // Resultado más reciente que contenga el paso.
        let mut mejor: Option<(&Evaluacion, Option<&c::Step>)> = None;
        for e in self.evaluaciones.values() {
            if !e.peticion.nodes.iter().any(|n| n.id == id) {
                continue;
            }
            let step = match &e.resultado {
                Resultado::Ok(ok) => ok.steps.iter().find(|s| id_paso(s) == id),
                _ => None,
            };
            let preferible = match mejor {
                None => true,
                Some((m, m_step)) => {
                    e.revision > m.revision
                        || (e.revision == m.revision && step.is_some() && m_step.is_none())
                }
            };
            if preferible {
                mejor = Some((e, step));
            }
        }
        // ¿Sigue siendo el mismo cálculo? Comparar el subgrafo del paso.
        let mismo = |e: &Evaluacion| {
            let Some(actual) = &actual else { return false };
            let ids: Vec<&str> = actual.iter().map(|n| n.id.as_str()).collect();
            let previo: Vec<&c::Node> = e
                .peticion
                .nodes
                .iter()
                .filter(|n| ids.contains(&n.id.as_str()))
                .collect();
            previo.len() == actual.len() && previo.iter().zip(actual).all(|(a, b)| *a == b)
        };
        let en_curso = self
            .activos
            .values()
            .chain(self.en_espera.iter().map(|(_, _, t)| t))
            .any(|t| {
                matches!(t.proposito, Proposito::Evaluar { .. })
                    && t.revision == Some(self.revision)
                    && t.peticion
                        .as_ref()
                        .is_some_and(|p| p.nodes.iter().any(|n| n.id == id))
            });
        let previo_step = mejor.and_then(|(_, s)| s.cloned());
        if en_curso || (self.envio_programado.is_some() && actual.is_some()) {
            if let Some((e, Some(step))) = mejor
                && mismo(e)
            {
                return EstadoPaso::Vigente(step.clone());
            }
            if self.estado_motor == EstadoMotor::Desconectado {
                return EstadoPaso::SinMotor;
            }
            return EstadoPaso::Ejecutando {
                anterior: previo_step,
            };
        }
        let Some((e, step)) = mejor else {
            return if self.estado_motor == EstadoMotor::Desconectado {
                EstadoPaso::SinMotor
            } else {
                EstadoPaso::Pendiente
            };
        };
        if !mismo(e) {
            return match step {
                Some(s) => EstadoPaso::Obsoleto(s.clone()),
                None if self.estado_motor == EstadoMotor::Desconectado => EstadoPaso::SinMotor,
                None => EstadoPaso::Pendiente,
            };
        }
        match (&e.resultado, step) {
            (Resultado::Ok(_), Some(s)) => EstadoPaso::Vigente(s.clone()),
            (Resultado::Ok(_), None) => EstadoPaso::Pendiente,
            (Resultado::Cancelado, _) => EstadoPaso::Cancelado,
            (Resultado::Error(f), _) => match f.error.node.as_deref() {
                Some(n) if n == id => EstadoPaso::Error(f.clone()),
                Some(n) if doc.es_ancestro(n, id) => EstadoPaso::Bloqueado {
                    causa: n.to_owned(),
                },
                // Error global o de otra rama: sin resultado propio todavía.
                None => EstadoPaso::Error(f.clone()),
                Some(_) => EstadoPaso::Pendiente,
            },
        }
    }

    /// Error vigente que afecta al paso, si lo hay.
    pub fn fallo(&self, doc: &Documento, id: &str) -> Option<c::Failed> {
        match self.estado(doc, id) {
            EstadoPaso::Error(f) => Some(f),
            EstadoPaso::Bloqueado { causa } => match self.estado(doc, &causa) {
                EstadoPaso::Error(f) => Some(f),
                _ => None,
            },
            _ => None,
        }
    }

    /// Vista previa del paso `objetivo` y si corresponde al documento actual.
    pub fn vista_de(&self, doc: &Documento, objetivo: &str) -> Option<(&Vista, bool)> {
        let vista = self.vista.as_ref()?;
        if vista.peticion.target != objetivo {
            return None;
        }
        let vigente = self
            .vista_deseada
            .as_ref()
            .is_some_and(|(id, offset)| id == objetivo && *offset == vista.offset)
            && doc
                .subgrafo(objetivo)
                .is_some_and(|n| n == vista.peticion.nodes);
        Some((vista, vigente))
    }

    /// ¿Algún error global (sin paso) en la revisión actual?
    pub fn errores_globales(&self) -> Vec<c::Failed> {
        self.evaluaciones
            .values()
            .filter(|e| e.revision == self.revision)
            .filter_map(|e| match &e.resultado {
                Resultado::Error(f) if f.error.node.is_none() => Some(f.clone()),
                _ => None,
            })
            .collect()
    }
}
