//! Documento de análisis editado por la interfaz.
//!
//! Solo describe el grafo y sus parámetros. No calcula nada: el motor es la
//! única fuente de resultados. La disposición visual vive aparte en
//! [`Disposicion`] y nunca entra en la petición al motor.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use vs_contract as c;

pub type PasoId = String;

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnaInfo {
    pub tipo: c::ColumnType,
    pub nombre: String,
    pub ausentes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dataset {
    /// Identificador asignado por el motor.
    pub id: String,
    /// Nombre visible (nombre del archivo sin ruta).
    pub nombre: String,
    pub filas: u64,
    pub columnas: Vec<ColumnaInfo>,
}

impl Dataset {
    pub fn desde_importado(importado: &c::Imported, nombre: String) -> Self {
        Self {
            id: importado.dataset.clone(),
            nombre,
            filas: importado.rows,
            columnas: importado
                .columns
                .iter()
                .map(|col| ColumnaInfo {
                    tipo: col.kind.clone(),
                    nombre: col.name.clone(),
                    ausentes: col.missing,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipoPaso {
    Tabla,
    Fuente,
    Calcular,
    Filtrar,
    /// Reduce una columna a uno o varios valores (media, mediana…).
    Resumir,
}

impl TipoPaso {
    pub fn clave(self) -> &'static str {
        match self {
            TipoPaso::Tabla => "paso.tabla",
            TipoPaso::Fuente => "paso.fuente",
            TipoPaso::Calcular => "paso.calcular",
            TipoPaso::Filtrar => "paso.filtrar",
            TipoPaso::Resumir => "paso.resumir",
        }
    }

    pub fn produce_tabla(self) -> bool {
        !matches!(self, TipoPaso::Resumir)
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Enlace {
    pub origen: PasoId,
    pub variable: String,
    pub clave: String,
    pub unidad: Option<(String, String)>,
}

/// Segundo operando de «Calcular columna».
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Operando {
    Modelo {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        enlace: Option<Enlace>,
        objetivo: String,
        extras: Vec<String>,
    },
    Numero(f64),
    Columna(String),
}

pub use c::Condicion;

/// Qué resume un paso «Resumir».
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Medida {
    /// Media del contrato v1 (`Operation::Mean`).
    Media,
    Estadistico(c::Statistic),
}

impl Medida {
    /// Identificador estable del catálogo del contrato.
    pub fn id(self) -> &'static str {
        use c::Statistic as S;
        match self {
            Medida::Media => "mean",
            Medida::Estadistico(s) => match s {
                S::CountValid => "count_valid",
                S::CountMissing => "count_missing",
                S::Sum => "sum",
                S::Min => "min",
                S::Max => "max",
                S::Range => "range",
                S::Median => "median",
                S::Quartiles => "quartiles",
                S::Percentile { .. } => "percentile",
                S::Iqr => "iqr",
                S::Variance { .. } => "variance",
                S::StandardDeviation { .. } => "standard_deviation",
            },
        }
    }

    /// Medida con sus parámetros por defecto a partir del id del catálogo.
    pub fn desde_id(id: &str) -> Option<Medida> {
        use c::Statistic as S;
        Some(match id {
            "mean" => Medida::Media,
            "count_valid" => Medida::Estadistico(S::CountValid),
            "count_missing" => Medida::Estadistico(S::CountMissing),
            "sum" => Medida::Estadistico(S::Sum),
            "min" => Medida::Estadistico(S::Min),
            "max" => Medida::Estadistico(S::Max),
            "range" => Medida::Estadistico(S::Range),
            "median" => Medida::Estadistico(S::Median),
            "quartiles" => Medida::Estadistico(S::Quartiles),
            "percentile" => Medida::Estadistico(S::Percentile { percent: 90.0 }),
            "iqr" => Medida::Estadistico(S::Iqr),
            "variance" => Medida::Estadistico(S::Variance { population: false }),
            "standard_deviation" => Medida::Estadistico(S::StandardDeviation { population: false }),
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Operacion {
    Supervivencia(c::Survival),
    Contraste(c::Hypothesis),
    Categoria {
        columna: String,
        valor: String,
    },
    Tabla {
        modo: c::Shape,
        columnas: Vec<String>,
    },
    Par {
        x: String,
        y: String,
        pearson: bool,
    },
    Fuente,
    /// `nombre = columna (operador) operando`.
    Calcular {
        columna: String,
        operador: c::Arithmetic,
        operando: Operando,
        nombre: String,
    },
    /// Conserva las filas cuya `columna` cumple `condicion`.
    Filtrar {
        columna: String,
        condicion: Condicion,
    },
    /// Resume `columna` omitiendo ausentes.
    Resumir {
        columna: String,
        medida: Medida,
    },
}

impl Operacion {
    pub fn enlace(&self) -> Option<&Enlace> {
        if let Self::Calcular {
            operando: Operando::Modelo { enlace, .. },
            ..
        } = self
        {
            enlace.as_ref()
        } else {
            None
        }
    }

    /// `nombre = columna × factor` (la forma de P0).
    pub fn calcular(columna: &str, factor: f64, nombre: &str) -> Self {
        Operacion::Calcular {
            columna: columna.to_owned(),
            operador: c::Arithmetic::Multiply,
            operando: Operando::Numero(factor),
            nombre: nombre.to_owned(),
        }
    }

    /// `columna ≥ umbral` (la forma de P0).
    pub fn filtrar(columna: &str, umbral: f64) -> Self {
        Operacion::Filtrar {
            columna: columna.to_owned(),
            condicion: Condicion::Comparar(c::Comparison::Ge, umbral),
        }
    }

    pub fn media(columna: &str) -> Self {
        Operacion::Resumir {
            columna: columna.to_owned(),
            medida: Medida::Media,
        }
    }

    pub fn es_media(&self) -> bool {
        matches!(
            self,
            Operacion::Resumir {
                medida: Medida::Media,
                ..
            }
        )
    }

    pub fn tipo(&self) -> TipoPaso {
        match self {
            Operacion::Tabla { .. } => TipoPaso::Tabla,
            Operacion::Supervivencia(_) | Operacion::Contraste(_) | Operacion::Par { .. } => {
                TipoPaso::Resumir
            }
            Operacion::Fuente => TipoPaso::Fuente,
            Operacion::Calcular { .. } => TipoPaso::Calcular,
            Operacion::Categoria { .. } | Operacion::Filtrar { .. } => TipoPaso::Filtrar,
            Operacion::Resumir { .. } => TipoPaso::Resumir,
        }
    }

    /// Identificador estable de la operación en `vs_contract::OPERATIONS`.
    pub fn id_catalogo(&self) -> &'static str {
        match self {
            Operacion::Tabla { modo, .. } => modo.id(),
            Operacion::Supervivencia(q) => crate::supervivencia::key(q),
            Operacion::Contraste(_) => "hypothesis",
            Operacion::Par { pearson, .. } => {
                if *pearson {
                    "pearson"
                } else {
                    "covariance"
                }
            }
            Operacion::Fuente => "source",
            Operacion::Calcular { .. } => "derive",
            Operacion::Categoria { .. } | Operacion::Filtrar { .. } => "filter",
            Operacion::Resumir { medida, .. } => medida.id(),
        }
    }

    /// Columna principal sobre la que actúa el paso.
    pub fn columna(&self) -> Option<&str> {
        match self {
            Operacion::Tabla { columnas, .. } => columnas.first().map(String::as_str),
            Operacion::Supervivencia(q) => Some(&q.time),
            Operacion::Contraste(q) => Some(&q.x),
            Operacion::Par { x, .. } => Some(x),
            Operacion::Fuente => None,
            Operacion::Calcular { columna, .. }
            | Operacion::Categoria { columna, .. }
            | Operacion::Filtrar { columna, .. }
            | Operacion::Resumir { columna, .. } => Some(columna),
        }
    }

    /// Columnas que lee o crea el paso (para resaltarlas en la tabla).
    pub fn columnas_usadas(&self) -> Vec<&str> {
        match self {
            Operacion::Tabla { columnas, .. } => columnas.iter().map(String::as_str).collect(),
            Operacion::Supervivencia(q) => q.columns(),
            Operacion::Contraste(q) => {
                if q.kind.single() {
                    vec![&q.x]
                } else {
                    vec![&q.x, &q.y]
                }
            }
            Operacion::Par { x, y, .. } => vec![x, y],
            Operacion::Fuente => Vec::new(),
            Operacion::Calcular {
                columna,
                operando,
                nombre,
                ..
            } => {
                let mut v = vec![columna.as_str()];
                if let Operando::Columna(otra) = operando {
                    v.push(otra);
                }
                if let Operando::Modelo {
                    objetivo, extras, ..
                } = operando
                {
                    v.push(objetivo);
                    v.extend(extras.iter().map(String::as_str));
                }
                v.push(nombre);
                v
            }
            Operacion::Categoria { columna, .. }
            | Operacion::Filtrar { columna, .. }
            | Operacion::Resumir { columna, .. } => {
                vec![columna]
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Paso {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub expandido: bool,
    pub id: PasoId,
    pub entrada: Option<PasoId>,
    pub op: Operacion,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub y: Vec<Operacion>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub enlaces: BTreeMap<String, Enlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conservar: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub alias: BTreeMap<String, String>,
}

impl Paso {
    pub fn nombre<'a>(&'a self, col: &'a str) -> &'a str {
        self.alias.get(col).map_or(col, String::as_str)
    }
    pub fn pendiente(&self) -> bool {
        matches!(&self.op,Operacion::Supervivencia(q) if q.columns().contains(&"")||matches!(&q.method,c::SurvivalMethod::Cox(xs) if xs.is_empty()))
            || matches!(&self.op,Operacion::Calcular{columna,operando:Operando::Modelo{objetivo,..},..} if columna.is_empty() || objetivo.is_empty())
    }
    pub fn visible(&self) -> Operacion {
        let mut op = self.op.clone();
        Self::renombrar(&mut op, &self.alias);
        op
    }
    fn renombrar(op: &mut Operacion, names: &BTreeMap<String, String>) {
        let rename = |v: &mut String| {
            if let Some(n) = names.get(v) {
                *v = n.clone()
            }
        };
        match op {
            Operacion::Calcular {
                columna, operando, ..
            } => {
                rename(columna);
                match operando {
                    Operando::Modelo {
                        objetivo, extras, ..
                    } => {
                        rename(objetivo);
                        extras.iter_mut().for_each(rename)
                    }
                    Operando::Columna(v) => rename(v),
                    _ => {}
                }
            }
            Operacion::Supervivencia(q) => {
                rename(&mut q.time);
                rename(&mut q.event);
                match &mut q.method {
                    c::SurvivalMethod::Cox(xs) => xs.iter_mut().for_each(rename),
                    c::SurvivalMethod::LogRank(g) => rename(g),
                    _ => {}
                }
            }
            Operacion::Contraste(q) => {
                rename(&mut q.x);
                rename(&mut q.y)
            }
            Operacion::Par { x, y, .. } => {
                rename(x);
                rename(y)
            }
            Operacion::Resumir { columna, .. } => rename(columna),
            Operacion::Tabla { columnas, .. } => columnas.iter_mut().for_each(rename),
            Operacion::Categoria { columna, .. } | Operacion::Filtrar { columna, .. } => {
                rename(columna)
            }
            Operacion::Fuente => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Documento {
    pub pregunta: String,
    /// Los cambios del análisis y el historial comparten los metadatos de la misma importación.
    pub dataset: Option<std::sync::Arc<Dataset>>,
    pub pasos: Vec<Paso>,
    siguiente: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorEdicion {
    NoExiste,
    Ciclo,
    EntradaNoEsTabla,
    MismoPaso,
}

impl Documento {
    pub fn paso(&self, id: &str) -> Option<&Paso> {
        self.pasos.iter().find(|p| p.id == id)
    }

    pub fn paso_mut(&mut self, id: &str) -> Option<&mut Paso> {
        self.pasos.iter_mut().find(|p| p.id == id)
    }

    pub fn fuente(&self) -> Option<&Paso> {
        self.pasos.iter().find(|p| p.op == Operacion::Fuente)
    }

    fn nuevo_id(&mut self, tipo: TipoPaso) -> PasoId {
        let prefijo = match tipo {
            TipoPaso::Tabla => "t",
            TipoPaso::Fuente => "s",
            TipoPaso::Calcular => "c",
            TipoPaso::Filtrar => "f",
            TipoPaso::Resumir => "m",
        };
        loop {
            self.siguiente += 1;
            let id = format!("{prefijo}{}", self.siguiente);
            if self.paso(&id).is_none() {
                return id;
            }
        }
    }

    /// Fija el dataset y garantiza un único paso fuente. Devuelve su id.
    pub fn usar_dataset(&mut self, dataset: Dataset) -> PasoId {
        self.dataset = Some(dataset.into());
        if let Some(fuente) = self.fuente() {
            return fuente.id.clone();
        }
        let id = self.nuevo_id(TipoPaso::Fuente);
        self.pasos.insert(
            0,
            Paso {
                expandido: false,
                y: vec![],
                alias: BTreeMap::new(),
                enlaces: BTreeMap::new(),
                conservar: None,
                id: id.clone(),
                entrada: None,
                op: Operacion::Fuente,
            },
        );
        id
    }

    /// La primera conexión fija la rama provisional hasta recibir Y.
    pub fn modelo_vacio(&mut self, operador: c::Arithmetic) -> PasoId {
        let id = self.nuevo_id(TipoPaso::Calcular);
        self.pasos.push(Paso {
            expandido: false,
            id: id.clone(),
            entrada: None,
            y: vec![],
            alias: BTreeMap::new(),
            enlaces: BTreeMap::new(),
            conservar: None,
            op: Operacion::Calcular {
                columna: String::new(),
                operador,
                nombre: operador.output_name().into(),
                operando: Operando::Modelo {
                    objetivo: String::new(),
                    extras: vec![],
                    enlace: None,
                },
            },
        });
        id
    }

    pub fn agregar(&mut self, entrada: &str, op: Operacion) -> Result<PasoId, ErrorEdicion> {
        let origen = self.paso(entrada).ok_or(ErrorEdicion::NoExiste)?;
        if !origen.op.tipo().produce_tabla() {
            return Err(ErrorEdicion::EntradaNoEsTabla);
        }
        let id = self.nuevo_id(op.tipo());
        let posicion = self
            .pasos
            .iter()
            .rposition(|p| p.id == entrada || self.es_ancestro(entrada, &p.id))
            .map_or(self.pasos.len(), |i| i + 1);
        self.pasos.insert(
            posicion,
            Paso {
                expandido: false,
                y: vec![],
                alias: BTreeMap::new(),
                enlaces: BTreeMap::new(),
                conservar: None,
                id: id.clone(),
                entrada: Some(entrada.to_owned()),
                op,
            },
        );
        Ok(id)
    }

    /// Inserta un paso entre `consumidor` y su entrada actual.
    pub fn insertar_antes(
        &mut self,
        consumidor: &str,
        op: Operacion,
    ) -> Result<PasoId, ErrorEdicion> {
        if !op.tipo().produce_tabla() {
            return Err(ErrorEdicion::EntradaNoEsTabla);
        }
        let entrada = self
            .paso(consumidor)
            .ok_or(ErrorEdicion::NoExiste)?
            .entrada
            .clone()
            .ok_or(ErrorEdicion::NoExiste)?;
        let id = self.agregar(&entrada, op)?;
        if let Some(p) = self.paso_mut(consumidor) {
            p.entrada = Some(id.clone());
        }
        self.reordenar();
        Ok(id)
    }

    /// Duplica un paso con la misma entrada (crea una rama paralela).
    pub fn pegar(&mut self, mut paso: Paso) -> Result<PasoId, ErrorEdicion> {
        if paso.op == Operacion::Fuente {
            return Err(ErrorEdicion::EntradaNoEsTabla);
        }
        if paso
            .op
            .enlace()
            .into_iter()
            .chain(paso.enlaces.values())
            .any(|e| self.paso(&e.origen).is_none())
        {
            return Err(ErrorEdicion::NoExiste);
        }
        let id = if let Some(origen) = &paso.entrada {
            self.agregar(origen, paso.op.clone())?
        } else if paso.pendiente() {
            let id = self.nuevo_id(paso.op.tipo());
            paso.id = id.clone();
            self.pasos.push(paso);
            return Ok(id);
        } else {
            return Err(ErrorEdicion::NoExiste);
        };
        paso.id = id.clone();
        *self.paso_mut(&id).unwrap() = paso;
        Ok(id)
    }

    pub fn reconectar(&mut self, id: &str, nueva_entrada: &str) -> Result<(), ErrorEdicion> {
        if id == nueva_entrada {
            return Err(ErrorEdicion::MismoPaso);
        }
        let destino = self.paso(nueva_entrada).ok_or(ErrorEdicion::NoExiste)?;
        if !destino.op.tipo().produce_tabla() {
            return Err(ErrorEdicion::EntradaNoEsTabla);
        }
        let paso = self.paso(id).ok_or(ErrorEdicion::NoExiste)?;
        if destino.op == Operacion::Fuente
            && matches!(
                paso.op,
                Operacion::Calcular {
                    operando: Operando::Modelo { .. },
                    ..
                }
            )
        {
            return Err(ErrorEdicion::EntradaNoEsTabla);
        }
        if paso.op == Operacion::Fuente {
            return Err(ErrorEdicion::NoExiste);
        }
        if self.descendientes(id).iter().any(|d| d == nueva_entrada) {
            return Err(ErrorEdicion::Ciclo);
        }
        if let Some(p) = self.paso_mut(id) {
            p.entrada = Some(nueva_entrada.to_owned());
        }
        self.reordenar();
        Ok(())
    }

    /// Pasos que se quedarían sin entrada al borrar `id`.
    pub fn impacto_borrado(&self, id: &str) -> Vec<PasoId> {
        self.descendientes(id)
    }

    /// Borra `id`. Con `reconectar` sus consumidores pasan a usar la entrada
    /// del paso borrado. Sin él se borran también todos sus descendientes.
    pub fn eliminar(&mut self, id: &str, reconectar: bool) -> Vec<PasoId> {
        let Some(paso) = self.paso(id).cloned() else {
            return Vec::new();
        };
        let mut borrados = vec![id.to_owned()];
        if reconectar && paso.entrada.is_some() {
            for p in &mut self.pasos {
                for e in p.enlaces.values_mut().filter(|e| e.origen == id) {
                    e.origen = paso.entrada.clone().unwrap_or_default();
                }
                if p.entrada.as_deref() == Some(id) {
                    p.entrada = paso.entrada.clone();
                }
                if let Operacion::Calcular {
                    operando:
                        Operando::Modelo {
                            enlace: Some(e), ..
                        },
                    ..
                } = &mut p.op
                    && e.origen == id
                {
                    e.origen = paso.entrada.clone().unwrap_or_default();
                }
            }
        } else {
            borrados.extend(self.descendientes(id));
        }
        self.pasos.retain(|p| !borrados.contains(&p.id));
        if paso.op == Operacion::Fuente {
            self.dataset = None;
        }
        borrados
    }

    pub fn consumidores(&self, id: &str) -> Vec<PasoId> {
        self.pasos
            .iter()
            .filter(|p| p.entrada.as_deref() == Some(id))
            .map(|p| p.id.clone())
            .collect()
    }

    pub fn descendientes(&self, id: &str) -> Vec<PasoId> {
        let mut salida = Vec::new();
        let dependientes = |id: &str| {
            self.pasos
                .iter()
                .filter(|p| {
                    p.entrada.as_deref() == Some(id)
                        || p.op.enlace().is_some_and(|e| e.origen == id)
                        || p.enlaces.values().any(|e| e.origen == id)
                })
                .map(|p| p.id.clone())
                .collect::<Vec<_>>()
        };
        let mut pendientes = dependientes(id);
        while let Some(siguiente) = pendientes.pop() {
            if !salida.contains(&siguiente) {
                pendientes.extend(dependientes(&siguiente));
                salida.push(siguiente);
            }
        }
        salida
    }

    /// Cadena desde la fuente hasta `id`, incluido.
    pub fn mismas_filas(&self, a: &str, b: &str) -> bool {
        let base = |id: &str| {
            self.ancestros(id).into_iter().rev().find(|id| {
                self.paso(id).is_some_and(|p| {
                    !matches!(
                        p.op,
                        Operacion::Calcular { .. }
                            | Operacion::Tabla {
                                modo: c::Shape::Select | c::Shape::Assemble,
                                ..
                            }
                    )
                })
            })
        };
        base(a).is_some_and(|root| {
            base(b).as_ref() == Some(&root)
                && !self.ancestros(&root).iter().any(|id| {
                    matches!(
                        self.paso(id).map(|p| &p.op),
                        Some(Operacion::Tabla {
                            modo: c::Shape::Long,
                            ..
                        })
                    )
                })
        })
    }
    pub fn ancestros(&self, id: &str) -> Vec<PasoId> {
        let mut cadena = Vec::new();
        let mut actual = self.paso(id);
        while let Some(p) = actual {
            if cadena.contains(&p.id) {
                break;
            }
            cadena.push(p.id.clone());
            actual = p.entrada.as_deref().and_then(|e| self.paso(e));
        }
        cadena.reverse();
        cadena
    }

    /// ¿Es `posible` ancestro (o igual) de `id`?
    pub fn es_ancestro(&self, posible: &str, id: &str) -> bool {
        self.ancestros(id).iter().any(|a| a == posible)
    }

    /// Pasos sin consumidores: son los objetivos de evaluación.
    pub fn hojas(&self) -> Vec<PasoId> {
        self.pasos
            .iter()
            .filter(|p| self.consumidores(&p.id).is_empty())
            .map(|p| p.id.clone())
            .collect()
    }

    /// Orden de dependencia estable con profundidad de rama (para la lista accesible).
    pub fn orden(&self) -> Vec<(PasoId, usize)> {
        let mut salida = Vec::new();
        let raices: Vec<_> = self.pasos.iter().filter(|p| p.entrada.is_none()).collect();
        fn visitar(doc: &Documento, id: &str, nivel: usize, salida: &mut Vec<(PasoId, usize)>) {
            if salida.iter().any(|(s, _)| s == id) {
                return;
            }
            salida.push((id.to_owned(), nivel));
            let hijos = doc.consumidores(id);
            let varios = hijos.len() > 1;
            for (i, hijo) in hijos.iter().enumerate() {
                let extra = usize::from(varios && i > 0);
                visitar(doc, hijo, nivel + extra, salida);
            }
        }
        for raiz in raices {
            visitar(self, &raiz.id, 0, &mut salida);
        }
        salida
    }

    fn reordenar(&mut self) {
        let orden: Vec<PasoId> = self.orden().into_iter().map(|(id, _)| id).collect();
        let posicion: HashMap<&str, usize> = orden
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i))
            .collect();
        self.pasos
            .sort_by_key(|p| posicion.get(p.id.as_str()).copied().unwrap_or(usize::MAX));
    }

    /// Columnas que salen de `id` según el documento. Es propagación de
    /// nombres, no cálculo: el motor valida la petición.
    pub fn columnas_salida(&self, id: &str) -> Vec<String> {
        let mut columnas = Vec::new();
        for paso_id in self.ancestros(id) {
            let Some(paso) = self.paso(&paso_id) else {
                continue;
            };
            columnas.extend(paso.enlaces.keys().cloned());
            match &paso.op {
                Operacion::Fuente => {
                    columnas = self
                        .dataset
                        .as_ref()
                        .map(|d| d.columnas.iter().map(|c| c.nombre.clone()).collect())
                        .unwrap_or_default();
                }
                Operacion::Calcular {
                    nombre, columna, ..
                } => {
                    if paso.op.enlace().is_some() {
                        columnas.push(columna.clone())
                    }
                    if let Some(extra) = &paso.conservar
                        && matches!(&paso.op,Operacion::Calcular{operador,..} if !operador.is_model())
                    {
                        columnas = extra.clone();
                    }
                    columnas.push(nombre.clone())
                }
                Operacion::Tabla {
                    modo,
                    columnas: elegidas,
                } => {
                    columnas = modo
                        .output(columnas.iter().map(String::as_str), elegidas)
                        .into_iter()
                        .map(str::to_owned)
                        .collect()
                }
                Operacion::Supervivencia(_) | Operacion::Contraste(_) | Operacion::Par { .. } => {
                    columnas.clear()
                }
                Operacion::Categoria { .. } | Operacion::Filtrar { .. } => {}
                Operacion::Resumir { .. } => columnas.clear(),
            }
            for n in &mut columnas {
                if let Some(alias) = paso.alias.get(n) {
                    *n = alias.clone()
                }
            }
        }
        columnas
    }

    /// Mientras se mantenga la identidad de fila, el montaje puede recuperar
    /// columnas del CSV omitidas en selecciones previas.
    pub fn disponibles_para_montaje(&self, entrada: &str) -> Vec<String> {
        let mut cols = self.columnas_salida(entrada);
        if !self.ancestros(entrada).iter().any(|id| {
            matches!(
                self.paso(id).map(|p| &p.op),
                Some(Operacion::Tabla {
                    modo: c::Shape::Long,
                    ..
                })
            )
        }) && let Some(ds) = &self.dataset
        {
            for c in &ds.columnas {
                if !cols.contains(&c.nombre) {
                    cols.push(c.nombre.clone());
                }
            }
        }
        cols
    }

    /// Columnas disponibles como entrada de `id`.
    pub fn columnas_entrada(&self, id: &str) -> Vec<String> {
        self.paso(id)
            .and_then(|p| p.entrada.as_deref())
            .map(|e| {
                let mut cols = self.columnas_salida(e);
                cols.extend(self.paso(id).unwrap().enlaces.keys().cloned());
                cols
            })
            .unwrap_or_default()
    }

    pub fn filtro_categoria(&self, rama: &str, campo: &str) -> Option<String> {
        self.ancestros(rama).iter().rev().find_map(|p| {
            let paso = self.paso(p)?;
            std::iter::once(&paso.op)
                .chain(&paso.y)
                .find_map(|op| match op {
                    Operacion::Categoria { columna, valor } if columna == campo => {
                        Some(valor.clone())
                    }
                    _ => None,
                })
        })
    }

    // Al cambiar el país de un filtro, la leyenda y el CSV deben seguir a la rama.
    pub fn actualizar_enlaces(&mut self) {
        for i in 0..self.pasos.len() {
            let paso = &self.pasos[i];
            if let Some(e) = paso.op.enlace()
                && let Some(entrada) = &paso.entrada
            {
                let origen = self
                    .filtro_categoria(&e.origen, "geo")
                    .unwrap_or_else(|| e.origen.clone());
                let alias = self.nombre_libre(entrada, &format!("{origen} · {}", e.variable));
                let paso = &mut self.pasos[i];
                if let Operacion::Calcular { columna, .. } = &mut paso.op {
                    if *columna != alias
                        && let Some(n) = paso.alias.remove(columna)
                    {
                        paso.alias.insert(alias.clone(), n);
                    }
                    *columna = alias
                }
            }
            let p = &mut self.pasos[i];
            if let Some(primary) = p.op.enlace() {
                for link in p.enlaces.values_mut() {
                    if link.origen == primary.origen && link.clave != c::SOURCE_ROW_KEY {
                        link.unidad.clone_from(&primary.unidad);
                        link.clave.clone_from(&primary.clave);
                    }
                }
            }
            if !p.alias.is_empty() || !p.enlaces.is_empty() {
                let usadas = p.op.columnas_usadas();
                p.enlaces.retain(|n, _| usadas.contains(&n.as_str()));
                p.alias
                    .retain(|nombre, _| usadas.contains(&nombre.as_str()));
            }
        }
    }

    /// Nombre de columna no usado aguas arriba de `entrada`.
    pub fn nombre_libre(&self, entrada: &str, base: &str) -> String {
        let existentes = self.columnas_salida(entrada);
        if !existentes.iter().any(|c| c == base) && !base.is_empty() {
            return base.to_owned();
        }
        (2..)
            .map(|i| format!("{base}_{i}"))
            .find(|n| !existentes.contains(n))
            .unwrap_or_default()
    }

    pub fn alias_local(&mut self, id: &str, col: &str, nuevo: &str) {
        let Some(p) = self.paso_mut(id) else { return };
        let previo = p.nombre(col).to_owned();
        if previo == nuevo {
            return;
        }
        if nuevo == col {
            p.alias.remove(col);
        } else {
            p.alias.insert(col.into(), nuevo.into());
        }
        // Solo las conexiones que reciben este resultado cambian de referencia.
        let cambios = BTreeMap::from([(previo.clone(), nuevo.to_owned())]);
        let mut cola = vec![id.to_string()];
        while let Some(origen) = cola.pop() {
            for p in &mut self.pasos {
                if let Operacion::Calcular {
                    operando:
                        Operando::Modelo {
                            enlace: Some(e), ..
                        },
                    ..
                } = &mut p.op
                    && e.origen == origen
                    && e.variable == previo
                {
                    e.variable = nuevo.into()
                }
                if p.entrada.as_deref() != Some(&origen) {
                    continue;
                }
                if matches!(&p.op,Operacion::Tabla{modo:c::Shape::Select|c::Shape::Assemble,columnas} if !columnas.contains(&previo))
                {
                    continue;
                }
                Paso::renombrar(&mut p.op, &cambios);
                for op in &mut p.y {
                    Paso::renombrar(op, &cambios)
                }
                if let Some(alias) = p.alias.remove(&previo) {
                    p.alias.insert(nuevo.into(), alias);
                } else {
                    cola.push(p.id.clone())
                }
            }
        }
    }

    fn original(&self, id: &str, col: &str) -> String {
        let mut nombre = col.to_string();
        for pid in self.ancestros(id).iter().rev() {
            if let Some(p) = self.paso(pid)
                && let Some((original, _)) = p.alias.iter().find(|(_, n)| **n == nombre)
            {
                nombre = original.clone()
            }
            if let Some(e) = self.paso(pid).and_then(|p| p.enlaces.get(&nombre)) {
                nombre = e.variable.clone()
            }
        }
        nombre
    }
    pub fn etiquetas_en(&self, id: &str, name: &str) -> Option<&[String]> {
        self.etiquetas(&self.original(id, name))
    }

    pub fn etiquetas(&self, name: &str) -> Option<&[String]> {
        let col = self
            .dataset
            .as_ref()?
            .columnas
            .iter()
            .find(|c| c.nombre == name)?;
        match &col.tipo {
            c::ColumnType::Category(v) => Some(v),
            _ => None,
        }
    }
    pub fn numericas(&self, entrada: &str) -> Vec<String> {
        let excluir: BTreeSet<_> = self
            .dataset
            .iter()
            .flat_map(|ds| {
                ds.columnas
                    .iter()
                    .filter(|c| {
                        !matches!(c.tipo, c::ColumnType::F64)
                            || (ds.filas > 0 && c.ausentes == ds.filas)
                    })
                    .map(|c| c.nombre.as_str())
            })
            .collect();
        let hay_alias = self
            .pasos
            .iter()
            .any(|p| !p.alias.is_empty() || !p.enlaces.is_empty());
        self.columnas_salida(entrada)
            .into_iter()
            .filter(|n| {
                if hay_alias {
                    !excluir.contains(self.original(entrada, n).as_str())
                } else {
                    !excluir.contains(n.as_str())
                }
            })
            .collect()
    }
    pub fn filtro(&self, id: &str, columna: String) -> Operacion {
        if let Some(labels) = self.etiquetas_en(id, &columna) {
            Operacion::Categoria {
                columna,
                valor: labels.first().cloned().unwrap_or_default(),
            }
        } else {
            Operacion::filtrar(&columna, 0.)
        }
    }
    /// Columna que un paso nuevo sobre `entrada` usará por defecto: la
    /// derivada más reciente o, si no hay, la primera que no sea `id`.
    pub fn columna_sugerida(&self, entrada: &str) -> String {
        let columnas = self.numericas(entrada);
        let derivada =
            self.ancestros(entrada)
                .into_iter()
                .rev()
                .find_map(|a| match &self.paso(&a)?.op {
                    Operacion::Calcular { nombre, .. } => Some(nombre.clone()),
                    _ => None,
                });
        derivada
            .filter(|d| columnas.contains(d))
            .or_else(|| {
                columnas
                    .iter()
                    .find(|c| !c.eq_ignore_ascii_case("id"))
                    .cloned()
            })
            .or_else(|| columnas.first().cloned())
            .unwrap_or_default()
    }

    /// Parámetros iniciales razonables para la operación `id` del catálogo
    /// sobre `entrada`. `None` si la interfaz no sabe construirla.
    pub fn operacion_sugerida(&self, entrada: &str, id: &str) -> Option<Operacion> {
        let columna = self.columna_sugerida(entrada);
        Some(match id {
            "km" | "logrank" | "cox" => Operacion::Supervivencia(c::Survival {
                time: String::new(),
                event: String::new(),
                method: match id {
                    "km" => c::SurvivalMethod::KaplanMeier,
                    "logrank" => c::SurvivalMethod::LogRank(String::new()),
                    _ => c::SurvivalMethod::Cox(vec![]),
                },
            }),
            "source" => Operacion::Fuente,
            "assemble" => Operacion::Tabla {
                modo: c::Shape::Assemble,
                columnas: Vec::new(),
            },
            "select" | "long" | "sort" | "complete" | "distinct" => {
                let modo = match id {
                    "select" => c::Shape::Select,
                    "long" => c::Shape::Long,
                    "sort" => c::Shape::Sort,
                    "complete" => c::Shape::Complete,
                    _ => c::Shape::Distinct,
                };
                let mut columnas = self.columnas_salida(entrada);
                if modo == c::Shape::Sort {
                    if columna.is_empty() {
                        columnas.truncate(1);
                    } else {
                        columnas = vec![columna];
                    }
                }
                if modo == c::Shape::Long {
                    columnas = self.numericas(entrada);
                }
                if modo == c::Shape::Long && columnas.len() > 1 {
                    columnas.retain(|n| !n.eq_ignore_ascii_case("id"));
                }
                Operacion::Tabla { modo, columnas }
            }
            "hypothesis" => {
                let cols = self.columnas_salida(entrada);
                let cat = self.numericas(entrada).is_empty();
                let x = if cat { cols.first()?.clone() } else { columna };
                let y = if cat {
                    cols.get(1)?.clone()
                } else {
                    String::new()
                };
                Operacion::Contraste(c::Hypothesis {
                    kind: if cat {
                        c::TestKind::ChiSquare
                    } else {
                        c::TestKind::OneT
                    },
                    x,
                    y,
                    null: 0.,
                    alpha: 0.05,
                    tail: c::Tail::Both,
                })
            }
            "covariance" | "pearson" => {
                let columnas = self.numericas(entrada);
                let y = columnas
                    .iter()
                    .find(|c| **c != columna && !c.eq_ignore_ascii_case("id"))
                    .or_else(|| columnas.iter().find(|c| **c != columna))?
                    .clone();
                Operacion::Par {
                    x: columna,
                    y,
                    pearson: id == "pearson",
                }
            }
            "standardize" | "rank" | "moving_average" => {
                let (operador, suffix) = match id {
                    "standardize" => (c::Arithmetic::Standardize, "z"),
                    "rank" => (c::Arithmetic::Rank, "rango"),
                    _ => (c::Arithmetic::MovingAverage { window: 3 }, "movil"),
                };
                Operacion::Calcular {
                    nombre: self.nombre_libre(entrada, &format!("{columna}_{suffix}")),
                    columna,
                    operador,
                    operando: Operando::Numero(1.0),
                }
            }
            "derive" => Operacion::Calcular {
                nombre: self.nombre_libre(entrada, &format!("{columna}_calc")),
                columna,
                operador: c::Arithmetic::Multiply,
                operando: Operando::Numero(1.0),
            },
            "filter" => self.filtro(
                entrada,
                if columna.is_empty() {
                    self.columnas_salida(entrada).into_iter().next()?
                } else {
                    columna
                },
            ),
            otro => Operacion::Resumir {
                columna,
                medida: Medida::desde_id(otro)?,
            },
        })
    }

    /// Nodos del contrato para `objetivo` y sus ancestros, ordenados por id para
    /// poder compararlos entre revisiones. `None` si el subgrafo está incompleto.
    pub fn subgrafo(&self, objetivo: &str) -> Option<Vec<c::Node>> {
        let dataset = self.dataset.as_ref()?;
        let cadena = self.ancestros(objetivo);
        let primero = self.paso(cadena.first()?)?;
        if primero.op != Operacion::Fuente {
            return None;
        }
        let mut nodos = Vec::new();
        for id in cadena {
            let paso = self.paso(&id)?;
            if paso.pendiente() {
                return None;
            }
            let mut local = paso.clone();
            for (i, (name, e)) in paso.enlaces.iter().enumerate() {
                let temp = format!("{id}/join/{i}");
                nodos.push(c::Node {
                    id: temp.clone(),
                    operation: c::Operation::Join {
                        input: local.entrada.replace(temp)?,
                        name: name.clone(),
                        link: self.enlace(e)?,
                    },
                });
            }
            let tabla = matches!(paso.op, Operacion::Tabla { .. });
            let temporal = format!("{id}/alias");
            if !paso.alias.is_empty() && !tabla {
                let mut names = paso.alias.clone();
                if paso.op.enlace().is_some()
                    && let Operacion::Calcular { columna, .. } = &paso.op
                {
                    names.remove(columna);
                }
                if !names.is_empty() {
                    nodos.push(c::Node {
                        id: temporal.clone(),
                        operation: c::Operation::Rename {
                            input: local.entrada.replace(temporal.clone())?,
                            names,
                        },
                    });
                }
                local.op = paso.visible();
            }
            let mut n = a_nodo(&local, &dataset.id)?;
            if !paso.y.is_empty()
                && let c::Operation::Filter { expr, .. } = &mut n.operation
            {
                let mut conditions = vec![expr.clone()];
                for op in &paso.y {
                    local.op = op.clone();
                    let c::Operation::Filter { expr, .. } = a_nodo(&local, &dataset.id)?.operation
                    else {
                        return None;
                    };
                    conditions.push(expr);
                }
                *expr = c::Expression::All { conditions };
            }
            if let Some(e) = self.paso(&n.id)?.op.enlace()
                && let c::Operation::Derive {
                    expr: c::Expression::Fit { link, .. },
                    ..
                } = &mut n.operation
            {
                *link = Some(self.enlace(e)?);
            }
            if tabla && !paso.alias.is_empty() {
                n.id = temporal.clone();
                nodos.push(n);
                n = c::Node {
                    id,
                    operation: c::Operation::Rename {
                        input: temporal,
                        names: paso.alias.clone(),
                    },
                };
            }
            nodos.push(n);
        }
        nodos.sort_by(|a, b| a.id.cmp(&b.id));
        Some(nodos)
    }

    fn enlace(&self, e: &Enlace) -> Option<Box<c::PredictorLink>> {
        if self.ancestros(&e.origen).iter().any(|id| {
            self.paso(id)
                .is_some_and(|p| p.op.enlace().is_some() || !p.enlaces.is_empty())
        }) {
            return None;
        }
        Some(Box::new(c::PredictorLink {
            branch: self.peticion(&e.origen, 0)?,
            column: e.variable.clone(),
            key: e.clave.clone(),
            unit: e.unidad.clone(),
        }))
    }
    pub fn solo_calculo(&mut self, id: Option<&String>) {
        if let Some(p) = id.and_then(|id| self.paso_mut(id))
            && matches!(p.op,Operacion::Calcular{operador,..} if !operador.is_model())
        {
            p.conservar = Some(vec![])
        }
    }
    pub fn peticion(&self, objetivo: &str, revision: u64) -> Option<c::Request> {
        Some(c::Request {
            version: c::VERSION,
            revision,
            target: objetivo.to_owned(),
            nodes: self.subgrafo(objetivo)?,
        })
    }
}

/// Traduce un paso al contrato. Las formas de P0 (`× número`, `≥ número` y
/// media) se emiten con los nodos v1 (`Mul`, `Ge`, `Mean`), que entiende
/// cualquier motor v1; el resto usa las formas de la entrega A.
fn a_nodo(paso: &Paso, dataset: &str) -> Option<c::Node> {
    let entrada = || paso.entrada.clone();
    let col = |nombre: &str| c::Operand::Column {
        column: nombre.to_owned(),
    };
    let num = |number: f64| c::Operand::Number { number };
    let operation = match &paso.op {
        Operacion::Tabla { modo, columnas } => c::Operation::Shape {
            input: entrada()?,
            kind: *modo,
            columns: columnas.clone(),
        },
        Operacion::Supervivencia(q) => c::Operation::Survival {
            input: entrada()?,
            spec: q.clone(),
        },
        Operacion::Contraste(q) => c::Operation::Test {
            input: entrada()?,
            test: q.clone(),
        },
        Operacion::Par { x, y, pearson } => c::Operation::Pair {
            input: entrada()?,
            x: x.clone(),
            y: y.clone(),
            correlation: *pearson,
        },
        Operacion::Fuente => c::Operation::Source {
            dataset: dataset.to_owned(),
        },
        Operacion::Calcular {
            columna,
            operador,
            operando,
            nombre,
        } => {
            let right = match operando {
                Operando::Numero(n) => num(*n),
                Operando::Columna(otra) => col(otra),
                Operando::Modelo { objetivo, .. } => col(objetivo),
            };
            let left = col(columna);
            let expr = match (operador, operando) {
                (
                    _,
                    Operando::Modelo {
                        objetivo, extras, ..
                    },
                ) => c::Expression::Fit {
                    link: None,
                    inputs: std::iter::once(columna.clone())
                        .chain(extras.iter().cloned())
                        .collect(),
                    target: objetivo.clone(),
                    operator: *operador,
                },
                (c::Arithmetic::Multiply, Operando::Numero(_)) => {
                    c::Expression::Mul { left, right }
                }
                _ => c::Expression::Arithmetic {
                    operator: *operador,
                    left,
                    right,
                },
            };
            c::Operation::Derive {
                keep: if operador.is_model() {
                    None
                } else {
                    paso.conservar
                        .as_ref()
                        .map(|extra| extra.iter().map(|c| paso.nombre(c).to_string()).collect())
                },
                input: entrada()?,
                name: nombre.clone(),
                expr,
            }
        }
        Operacion::Categoria { columna, valor } => c::Operation::Filter {
            input: entrada()?,
            expr: c::Expression::TextEquals {
                value: col(columna),
                label: valor.clone(),
            },
        },
        Operacion::Filtrar { columna, condicion } => {
            let expr = match *condicion {
                Condicion::Comparar(c::Comparison::Ge, n) => c::Expression::Ge {
                    left: col(columna),
                    right: num(n),
                },
                Condicion::Comparar(operator, n) => c::Expression::Compare {
                    operator,
                    left: col(columna),
                    right: num(n),
                },
                Condicion::Entre(a, b) => c::Expression::Between {
                    value: col(columna),
                    lower: num(a),
                    upper: num(b),
                },
                Condicion::Presente => c::Expression::IsPresent {
                    value: col(columna),
                },
                Condicion::Ausente => c::Expression::IsMissing {
                    value: col(columna),
                },
            };
            c::Operation::Filter {
                input: entrada()?,
                expr,
            }
        }
        Operacion::Resumir {
            columna,
            medida: Medida::Media,
        } => c::Operation::Mean {
            input: entrada()?,
            column: columna.clone(),
            missing: c::Missing::Omit,
        },
        Operacion::Resumir {
            columna,
            medida: Medida::Estadistico(statistic),
        } => c::Operation::Summary {
            input: entrada()?,
            column: columna.clone(),
            statistic: *statistic,
        },
    };
    Some(c::Node {
        id: paso.id.clone(),
        operation,
    })
}

/// Posiciones de tarjetas en el lienzo (coordenadas de escena). Fuera del grafo.
#[derive(Debug, Clone, Default)]
pub struct Disposicion {
    pub automaticos: Vec<PasoId>,
    pub posiciones: BTreeMap<PasoId, [f32; 2]>,
}

impl Disposicion {
    pub const ANCHO: f32 = 230.0;
    pub const SEPARACION_X: f32 = 290.0;
    pub const SEPARACION_Y: f32 = 150.0;

    /// Coloca los pasos sin posición a la derecha de su entrada, evitando solapes.
    pub fn completar(&mut self, doc: &Documento) {
        self.posiciones.retain(|id, _| doc.paso(id).is_some());
        for (id, _) in doc.orden() {
            if self.posiciones.contains_key(&id) {
                continue;
            }
            let paso = doc.paso(&id).expect("orden solo lista pasos existentes");
            let base = paso
                .entrada
                .as_deref()
                .and_then(|e| self.posiciones.get(e))
                .map_or([0.0, 0.0], |[x, y]| [x + Self::SEPARACION_X, *y]);
            self.colocar(doc, id, base);
        }
    }
    pub fn colocar(&mut self, doc: &Documento, id: String, base: [f32; 2]) {
        self.posiciones.remove(&id);
        let paso = doc.paso(&id).unwrap();
        let mut candidato = base;
        let height = crate::lienzo::alto(paso);
        let mut occupied: Vec<_> = self
            .posiciones
            .iter()
            .filter(|(_, q)| (q[0] - base[0]).abs() < Self::ANCHO + 16.)
            .filter_map(|(other, q)| Some((q[1], q[1] + crate::lienzo::alto(doc.paso(other)?))))
            .collect();
        occupied.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (top, bottom) in occupied {
            if candidato[1] + height + 16. <= top {
                break;
            }
            candidato[1] = candidato[1].max(bottom + 16.);
        }
        self.posiciones.insert(id, candidato);
    }

    /// Distribye resultados hermanos sin mover las tarjetas ya colocadas.
    pub fn agrupar_resultados(
        &mut self,
        doc: &Documento,
        ids: &[PasoId],
        size: eframe::egui::Vec2,
    ) {
        self.automaticos.clear();
        let leaves: Vec<_> = ids
            .iter()
            .filter_map(|id| doc.paso(id))
            .filter(|p| !p.op.tipo().produce_tabla())
            .collect();
        if leaves.len() < 3 {
            return;
        }
        let Some(parent) = leaves[0].entrada.as_deref() else {
            return;
        };
        if leaves
            .iter()
            .any(|p| p.entrada.as_deref() != Some(parent) || !p.enlaces.is_empty())
        {
            return;
        }
        let Some(&[x, y]) = self.posiciones.get(parent) else {
            return;
        };
        let Some(source) = doc.paso(parent) else {
            return;
        };
        let axis = y + crate::lienzo::alto(source) / 2.;
        let heights: Vec<_> = leaves.iter().map(|p| crate::lienzo::alto(p)).collect();
        let other: Vec<_> = doc
            .pasos
            .iter()
            .filter(|p| !leaves.iter().any(|l| l.id == p.id))
            .filter_map(|p| {
                self.posiciones
                    .get(&p.id)
                    .map(|[a, b]| (*a, *b, *b + crate::lienzo::alto(p)))
            })
            .collect();
        let left = other.iter().fold(x, |v, o| v.min(o.0));
        let mut best = 0.;
        for columns in 1..=leaves.len().div_ceil(2).min(8) {
            let mut locations = Vec::new();
            let mut top_edge = other.iter().fold(axis, |v, o| v.min(o.1));
            let mut bottom = other.iter().fold(axis, |v, o| v.max(o.2));
            for col in 0..columns {
                let first = locations.len();
                let remaining = leaves.len() - first;
                let last = col + 1 == columns;
                let count = if last {
                    remaining
                } else {
                    2 * (remaining / (2 * (columns - col))).max(1)
                };
                let group = &heights[first..first + count];
                let height = group.iter().sum::<f32>() + 16. * (count - 1) as f32;
                // Un pasillo central permite llevar cables a la siguiente columna.
                let offset = if last {
                    height / 2.
                } else {
                    group[..count / 2].iter().sum::<f32>() + 16. * (count / 2) as f32
                };
                let mut top = axis - offset;
                for (j, h) in group.iter().enumerate() {
                    if !last && j == count / 2 {
                        top += 16.;
                    }
                    locations.push([x + (col + 1) as f32 * Self::SEPARACION_X, top]);
                    top_edge = top_edge.min(top);
                    bottom = bottom.max(top + h);
                    top += h + 16.;
                }
            }
            if locations.iter().zip(&heights).any(|([a, b], h)| {
                other.iter().any(|(ox, oy, end)| {
                    (a - ox).abs() < Self::ANCHO + 16. && *b < end + 16. && b + h + 16. > *oy
                })
            }) {
                continue;
            }
            let width = x - left + columns as f32 * Self::SEPARACION_X + Self::ANCHO + 60.;
            let scale = (size.x / width).min(size.y / (bottom - top_edge + 72.));
            if scale > best {
                best = scale;
                self.automaticos = leaves.iter().map(|p| p.id.clone()).collect();
                self.posiciones
                    .extend(leaves.iter().map(|p| p.id.clone()).zip(locations));
            }
        }
    }

    /// Hace sitio para un paso insertado: desplaza a la derecha los descendientes.
    pub fn abrir_hueco(&mut self, doc: &Documento, insertado: &str) {
        for d in doc.descendientes(insertado) {
            if let Some(p) = self.posiciones.get_mut(&d) {
                p[0] += Self::SEPARACION_X;
            }
        }
    }
}

/// Historial de deshacer y rehacer por operaciones completas.
#[derive(Debug, Default)]
pub struct Historial {
    atras: Vec<Documento>,
    adelante: Vec<Documento>,
}

impl Historial {
    const LIMITE: usize = 200;

    /// Registra el estado previo a una operación.
    pub fn registrar(&mut self, antes: Documento) {
        if self.atras.last() == Some(&antes) {
            return;
        }
        self.atras.push(antes);
        if self.atras.len() > Self::LIMITE {
            self.atras.remove(0);
        }
        self.adelante.clear();
    }

    pub fn deshacer(&mut self, actual: &mut Documento) -> bool {
        let Some(previo) = self.atras.pop() else {
            return false;
        };
        self.adelante.push(std::mem::replace(actual, previo));
        true
    }

    pub fn rehacer(&mut self, actual: &mut Documento) -> bool {
        let Some(siguiente) = self.adelante.pop() else {
            return false;
        };
        self.atras.push(std::mem::replace(actual, siguiente));
        true
    }

    pub fn puede_deshacer(&self) -> bool {
        !self.atras.is_empty()
    }

    pub fn puede_rehacer(&self) -> bool {
        !self.adelante.is_empty()
    }
}

/// Conjunto de ids para resaltar orígenes de un paso.
pub fn origenes(doc: &Documento, id: &str) -> BTreeSet<PasoId> {
    doc.ancestros(id).into_iter().collect()
}

#[cfg(test)]
pub(crate) mod pruebas {
    use super::*;

    pub fn dataset_scores() -> Dataset {
        Dataset {
            id: "scores".into(),
            nombre: "scores.csv".into(),
            filas: 5,
            columnas: vec![
                ColumnaInfo {
                    tipo: c::ColumnType::F64,
                    nombre: "id".into(),
                    ausentes: 0,
                },
                ColumnaInfo {
                    tipo: c::ColumnType::F64,
                    nombre: "aciertos".into(),
                    ausentes: 1,
                },
            ],
        }
    }

    /// Construye el recorrido de producto: fuente → puntos → filtro → media.
    pub fn recorrido() -> (Documento, [PasoId; 4]) {
        let mut doc = Documento::default();
        let s = doc.usar_dataset(dataset_scores());
        let d = doc
            .agregar(&s, Operacion::calcular("aciertos", 2.0, "puntos"))
            .unwrap();
        let f = doc.agregar(&d, Operacion::filtrar("puntos", 4.0)).unwrap();
        let m = doc.agregar(&f, Operacion::media("puntos")).unwrap();
        (doc, [s, d, f, m])
    }

    #[test]
    fn historial_comparte_columnas_hasta_cambiar_de_archivo() {
        let (mut doc, _) = recorrido();
        let anterior = doc.clone();
        let antes = anterior.dataset.as_ref().unwrap();
        assert!(std::sync::Arc::ptr_eq(antes, doc.dataset.as_ref().unwrap()));
        let mut otro = dataset_scores();
        otro.columnas.clear();
        doc.usar_dataset(otro);
        assert!(doc.dataset.unwrap().columnas.is_empty());
        assert_eq!(antes.columnas.len(), 2);
    }

    #[test]
    fn la_peticion_equivale_al_ejemplo_del_contrato() {
        let (doc, [_, _, _, m]) = recorrido();
        let peticion = doc.peticion(&m, 1).unwrap();
        // Mismos tipos y parámetros que contract/request.json, con ids propios.
        let ops: Vec<_> = peticion.nodes.iter().map(|n| &n.operation).collect();
        assert_eq!(ops.len(), 4);
        assert!(ops.iter().any(|o| matches!(o,
            c::Operation::Derive { name, expr: c::Expression::Mul { right: c::Operand::Number { number }, .. }, .. }
            if name == "puntos" && *number == 2.0)));
        assert!(ops.iter().any(|o| matches!(o,
            c::Operation::Filter { expr: c::Expression::Ge { right: c::Operand::Number { number }, .. }, .. }
            if *number == 4.0)));
        assert_eq!(peticion.target, m);
        assert_eq!(peticion.version, c::VERSION);
    }

    #[test]
    fn subgrafo_solo_incluye_ancestros() {
        let (mut doc, [_, d, _, m]) = recorrido();
        let otra = doc.agregar(&d, Operacion::media("puntos")).unwrap();
        let sub = doc.subgrafo(&otra).unwrap();
        assert_eq!(sub.len(), 3);
        assert!(sub.iter().all(|n| n.id != m));
        assert_eq!(doc.hojas(), vec![m, otra]);
    }

    #[test]
    fn insertar_reconectar_y_ciclos() {
        let (mut doc, [s, d, f, m]) = recorrido();
        let nuevo = doc
            .insertar_antes(&f, doc.operacion_sugerida(&d, "derive").unwrap())
            .unwrap();
        assert_eq!(
            doc.paso(&f).unwrap().entrada.as_deref(),
            Some(nuevo.as_str())
        );
        assert_eq!(doc.reconectar(&d, &f), Err(ErrorEdicion::Ciclo));
        assert_eq!(doc.reconectar(&f, &m), Err(ErrorEdicion::EntradaNoEsTabla));
        assert!(doc.reconectar(&f, &d).is_ok());
        assert_eq!(doc.ancestros(&m), vec![s, d, f, m.clone()]);
    }

    #[test]
    fn borrar_con_dependientes_o_reconectando() {
        let (doc, [_, d, f, m]) = recorrido();
        assert_eq!(doc.impacto_borrado(&f), vec![m.clone()]);
        let mut a = doc.clone();
        assert_eq!(a.eliminar(&f, false), vec![f.clone(), m.clone()]);
        let mut b = doc.clone();
        b.eliminar(&f, true);
        assert_eq!(b.paso(&m).unwrap().entrada.as_deref(), Some(d.as_str()));
    }

    #[test]
    fn sugerencias_y_nombres_libres() {
        let (doc, [s, d, ..]) = recorrido();
        assert_eq!(doc.nombre_libre(&d, "puntos"), "puntos_2");
        assert_eq!(
            doc.operacion_sugerida(&d, "mean").unwrap(),
            Operacion::media("puntos")
        );
        assert_eq!(
            doc.operacion_sugerida(&s, "filter").unwrap(),
            Operacion::filtrar("aciertos", 0.0)
        );
        assert_eq!(doc.columnas_salida(&d), vec!["id", "aciertos", "puntos"]);
    }

    #[test]
    fn deshacer_y_rehacer_operaciones_completas() {
        let (mut doc, [_, _, f, _]) = recorrido();
        let mut historial = Historial::default();
        historial.registrar(doc.clone());
        if let Some(Paso {
            op: Operacion::Filtrar { condicion, .. },
            ..
        }) = doc.paso_mut(&f)
        {
            *condicion = Condicion::Comparar(c::Comparison::Ge, 6.0);
        }
        let editado = doc.clone();
        assert!(historial.deshacer(&mut doc));
        assert!(doc.paso(&f).unwrap().op == Operacion::filtrar("puntos", 4.0));
        assert!(historial.rehacer(&mut doc));
        assert_eq!(doc, editado);
    }

    #[test]
    fn la_entrega_a_usa_las_formas_nuevas_del_contrato() {
        let (mut doc, [_, d, f, _]) = recorrido();
        let md = doc
            .agregar(
                &f,
                Operacion::Resumir {
                    columna: "puntos".into(),
                    medida: Medida::desde_id("median").unwrap(),
                },
            )
            .unwrap();
        if let Some(p) = doc.paso_mut(&d) {
            p.op = Operacion::Calcular {
                columna: "aciertos".into(),
                operador: c::Arithmetic::Add,
                operando: Operando::Columna("id".into()),
                nombre: "puntos".into(),
            };
        }
        if let Some(p) = doc.paso_mut(&f) {
            p.op = Operacion::Filtrar {
                columna: "puntos".into(),
                condicion: Condicion::Entre(4.0, 8.0),
            };
        }
        let nodos = doc.subgrafo(&md).unwrap();
        // El JSON del nodo de mediana es el publicado en docs/estado-sol.md.
        let mediana = nodos.iter().find(|n| n.id == md).unwrap();
        let json = serde_json::to_value(mediana).unwrap();
        assert_eq!(json["op"], "summary");
        assert_eq!(json["statistic"]["method"], "median");
        assert!(nodos.iter().any(|n| matches!(
            &n.operation,
            c::Operation::Derive {
                expr: c::Expression::Arithmetic {
                    operator: c::Arithmetic::Add,
                    ..
                },
                ..
            }
        )));
        assert!(nodos.iter().any(|n| matches!(
            &n.operation,
            c::Operation::Filter {
                expr: c::Expression::Between { .. },
                ..
            }
        )));
        // Todas las operaciones del catálogo salvo la fuente se pueden construir.
        for spec in c::OPERATIONS.iter().filter(|s| s.table_input) {
            let op = doc.operacion_sugerida(&f, spec.id).unwrap();
            assert_eq!(op.id_catalogo(), spec.id);
        }
    }

    #[test]
    fn disposicion_sin_solapes() {
        let (mut doc, [_, d, ..]) = recorrido();
        doc.agregar(&d, Operacion::media("puntos")).unwrap();
        let mut disp = Disposicion::default();
        disp.completar(&doc);
        let pos: Vec<_> = disp.posiciones.values().collect();
        for (i, a) in pos.iter().enumerate() {
            for b in &pos[i + 1..] {
                assert!(a != b);
            }
        }
    }
}
