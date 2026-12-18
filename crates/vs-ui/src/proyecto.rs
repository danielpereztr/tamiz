//! Archivo local. Una línea JSON describe el análisis y el resto es la tabla original.
use crate::{
    app::App,
    documento::{Dataset, Documento, Operacion, Paso},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

#[derive(Serialize, Deserialize)]
struct Proyecto {
    #[serde(skip)]
    dataset: String,
    version: u32,
    #[serde(default)]
    tamiz: String,
    filas: u64,
    columnas: Vec<String>,
    pregunta: String,
    pasos: Vec<Paso>,
    posiciones: BTreeMap<String, [f32; 2]>,
    seleccion: Option<String>,
}

impl Proyecto {
    fn valido(&self) -> bool {
        if self.version != 1 || self.pasos.is_empty() || self.pasos.len() > 512 {
            return false;
        }
        let pasos: HashMap<_, _> = self.pasos.iter().map(|p| (&p.id, p)).collect();
        if pasos.len() != self.pasos.len()
            || self
                .pasos
                .iter()
                .filter(|p| p.op == Operacion::Fuente)
                .count()
                != 1
        {
            return false;
        }
        for paso in &self.pasos {
            if paso.id.is_empty() || paso.id.len() > 80 {
                return false;
            }
            if let Operacion::Calcular {
                operador, operando, ..
            } = &paso.op
                && operador.is_model()
                    != matches!(operando, crate::documento::Operando::Modelo { .. })
            {
                return false;
            }
            for e in paso.op.enlace().into_iter().chain(paso.enlaces.values()) {
                let Some(mut origen) = pasos.get(&e.origen).copied() else {
                    return false;
                };
                for _ in 0..self.pasos.len() {
                    if !origen.enlaces.is_empty()
                        || origen.op.enlace().is_some()
                        || !origen.op.tipo().produce_tabla()
                    {
                        return false;
                    }
                    let Some(padre) = origen.entrada.as_ref().and_then(|id| pasos.get(id)) else {
                        break;
                    };
                    origen = padre;
                }
            }
            if !paso.y.is_empty()
                && (paso.op.tipo() != crate::documento::TipoPaso::Filtrar
                    || paso
                        .y
                        .iter()
                        .any(|op| op.tipo() != crate::documento::TipoPaso::Filtrar))
            {
                return false;
            }
            if paso.entrada.is_none() && paso.pendiente() {
                continue;
            }
            let mut actual = paso;
            for _ in 0..self.pasos.len() {
                if actual.op == Operacion::Fuente {
                    break;
                }
                let Some(padre) = actual.entrada.as_ref().and_then(|id| pasos.get(id)) else {
                    return false;
                };
                if !padre.op.tipo().produce_tabla() {
                    return false;
                }
                actual = padre;
            }
            if actual.op != Operacion::Fuente || actual.entrada.is_some() {
                return false;
            }
        }
        self.posiciones
            .iter()
            .all(|(id, xy)| pasos.contains_key(id) && xy.iter().all(|v| v.abs() < 1e6))
            && self
                .seleccion
                .as_ref()
                .is_none_or(|id| pasos.contains_key(id))
    }
}

#[derive(Default)]
pub(crate) struct Archivo {
    guardado: Option<Proyecto>,
    pendiente: Option<Proyecto>,
    exportando: bool,
    pub selector: Option<Box<dyn FnMut() -> Option<PathBuf>>>,
}
impl App {
    pub fn nuevo_csv(&mut self) {
        self.archivo.guardado = None;
    }
    pub fn guardando(&self) -> bool {
        self.archivo.exportando || self.archivo.pendiente.is_some()
    }
    pub fn sin_cambios(&self) -> bool {
        self.archivo.guardado.as_ref().is_some_and(|p| {
            self.doc.dataset.as_ref().is_some_and(|d| d.id == p.dataset)
                && p.pregunta == self.doc.pregunta
                && p.pasos == self.doc.pasos
                && p.posiciones == self.disp.posiciones
        })
    }
    pub fn guardar(&mut self) {
        if self.guardando() {
            return;
        }
        let Some(d) = &self.doc.dataset else { return };
        let Some(mut path) = self.archivo.selector.as_mut().and_then(|f| f()) else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("tamiz");
            if path.exists() {
                self.notificar(crate::textos::tr(
                    "Ya existe el archivo. Elige el nombre completo para confirmar la sustitución.",
                ));
                return;
            }
        }
        let p = Proyecto {
            dataset: d.id.clone(),
            version: 1,
            tamiz: env!("CARGO_PKG_VERSION").into(),
            filas: d.filas,
            columnas: d.columnas.iter().map(|c| c.nombre.clone()).collect(),
            pregunta: self.doc.pregunta.clone(),
            pasos: self.doc.pasos.clone(),
            posiciones: self.disp.posiciones.clone(),
            seleccion: self.sel.clone(),
        };
        let Ok(header) = serde_json::to_string(&p) else {
            self.notificar(crate::textos::tr("No se pudo preparar el proyecto."));
            return;
        };
        if !p.valido() || header.len() > vs_contract::MAX_HEADER {
            self.notificar(crate::textos::tr(
                "Revisa el flujo. El proyecto admite hasta 512 pasos y 2 MB de configuración.",
            ));
            return;
        }
        if self.sesion.guardar(d.id.clone(), path, header) {
            self.archivo.pendiente = Some(p);
        } else {
            self.notificar(crate::textos::tr(
                "El motor no está disponible para guardar.",
            ));
        }
    }
    pub fn exportar_nodo(&mut self, id: &str, ext: &str) {
        if self.guardando() {
            return;
        }
        let Some(mut path) = self.exportar_csv.as_mut().and_then(|f| f(ext)) else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension(ext);
            if path.exists() {
                self.notificar(
                    "El archivo ya existe. Escribe el nombre completo con su extensión para sustituirlo.",
                );
                return;
            }
        }
        self.archivo.exportando = self.sesion.exportar(&self.doc, id, path);
        if !self.archivo.exportando {
            self.notificar(crate::textos::tr("No se pudo iniciar la exportación."));
        }
    }
    pub fn fin_guardado(&mut self) {
        if let Some(ok) = self.sesion.guardado.take() {
            if std::mem::take(&mut self.archivo.exportando) {
                self.notificar(if ok {
                    "Nodo exportado."
                } else {
                    "No se pudo exportar. Revisa la extensión, los permisos y la instalación de R con haven y writexl."
                });
                return;
            }
            let pendiente = self.archivo.pendiente.take();
            if ok {
                self.archivo.guardado = pendiente;
                self.notificar(crate::textos::tr("Proyecto guardado con sus datos."));
            } else {
                self.notificar(
                    "No se pudo guardar. Comprueba permisos, espacio y extensión .tamiz.",
                );
            }
        }
    }
    pub fn restaurar(&mut self, header: &str, datos: Dataset) {
        let Some(mut p) = serde_json::from_str::<Proyecto>(header)
            .ok()
            .filter(Proyecto::valido)
        else {
            self.notificar(crate::textos::tr(
                "Proyecto inválido o de otra versión. Se conserva el análisis abierto.",
            ));
            return;
        };
        if p.filas != datos.filas
            || !p
                .columnas
                .iter()
                .eq(datos.columnas.iter().map(|c| &c.nombre))
        {
            self.notificar(crate::textos::tr(
                "El proyecto está incompleto. Se conserva el análisis abierto.",
            ));
            return;
        }
        p.dataset.clone_from(&datos.id);
        let mut d = Documento::default();
        d.usar_dataset(datos);
        d.pasos.clone_from(&p.pasos);
        d.pregunta.clone_from(&p.pregunta);
        self.disp.automaticos.clear();
        self.disp.posiciones.clone_from(&p.posiciones);
        self.editar(|doc| *doc = d);
        self.borradores.clear();
        self.ver_antes = false;
        self.ficha = None;
        self.columna_resaltada = None;
        self.ver_datos = None;
        self.seleccionar(
            p.seleccion
                .clone()
                .or_else(|| self.doc.fuente().map(|p| p.id.clone())),
        );
        self.archivo.guardado = Some(p);
        self.encuadrar = true;
        self.vista_estrecha = crate::app::VistaEstrecha::Lienzo;
        self.lateral = crate::app::Lateral::Operaciones;
    }
}
