//! Traducción de diagnósticos del motor a mensajes con una acción.

use crate::documento::{Documento, Operacion, PasoId, TipoPaso};
use crate::textos::{t, tf};
use vs_contract::Diagnostic;

#[derive(Debug, Clone, PartialEq)]
pub enum Accion {
    /// Seleccionar el paso y llevar el foco a su inspector.
    EditarPaso(PasoId),
    /// Abrir de nuevo el diálogo de datos.
    ElegirArchivo,
    /// Reintentar la última operación.
    Reintentar,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mensaje {
    pub titulo: String,
    pub detalle: String,
    /// Código original, siempre visible para soporte.
    pub codigo: String,
    pub accion: Option<(String, Accion)>,
}

fn nombre_paso(doc: &Documento, id: &str) -> String {
    doc.paso(id)
        .map(|p| crate::catalogo::titulo_paso(&p.op, &crate::formato::Formato::default()))
        .unwrap_or_else(|| id.to_owned())
}

/// Detalles diagnósticos legibles («fila 4 · columna aciertos»).
fn ubicacion(diag: &Diagnostic) -> String {
    let obj = diag.details.as_object();
    let campo = |nombres: &[&str]| {
        nombres.iter().find_map(|n| {
            obj?.get(*n)
                .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
        })
    };
    let mut partes = Vec::new();
    if let Some(fila) = campo(&["row", "line", "fila"]) {
        partes.push(tf("error.ubicacion.fila", &[("fila", &fila)]));
    }
    if let Some(col) = campo(&["column", "columna"]) {
        partes.push(tf("error.ubicacion.columna", &[("columna", &col)]));
    }
    partes.join(" · ")
}

pub fn traducir(diag: &Diagnostic, doc: &Documento) -> Mensaje {
    let paso = diag.node.as_deref();
    let nombre = paso.map(|p| nombre_paso(doc, p)).unwrap_or_default();
    let editar = |id: &str, clave: &str| {
        Some((
            tf(clave, &[("paso", &nombre_paso(doc, id))]),
            Accion::EditarPaso(id.to_owned()),
        ))
    };
    let lugar = ubicacion(diag);
    let (titulo, detalle, accion) = match diag.code.as_str() {
        "TEST_SETTINGS"|"TEST_GROUPS"|"TEST_UNDEFINED"|"TEST_BINARY"=>(crate::catalogo::nombre("hypothesis").into(),crate::contrastes::error(&diag.code).into(),None),
        "NO_VALID_VALUES" => {
            // Señalar el filtro más cercano aguas arriba, que suele ser la causa.
            let filtro = paso.and_then(|p| {
                doc.ancestros(p).into_iter().rev().find(|a| {
                    doc.paso(a)
                        .is_some_and(|x| x.op.tipo() == TipoPaso::Filtrar)
                })
            });
            match filtro {
                Some(f) => {
                    let condicion = match doc.paso(&f).map(|p| &p.op) {
                        Some(Operacion::Filtrar { columna, condicion }) => {
                            crate::catalogo::texto_condicion(
                                columna,
                                *condicion,
                                &crate::formato::Formato::default(),
                            )
                        }
                        _ => String::new(),
                    };
                    (
                        t("error.sin_filas.titulo").to_owned(),
                        tf(
                            "error.sin_filas.filtro",
                            &[("condicion", &condicion), ("paso", &nombre)],
                        ),
                        editar(&f, "accion.editar_paso"),
                    )
                }
                None => (
                    t("error.sin_valores.titulo").to_owned(),
                    tf("error.sin_valores.detalle", &[("paso", &nombre)]),
                    paso.and_then(|p| editar(p, "accion.editar_paso")),
                ),
            }
        }
        "UNDEFINED_SCALE" => (crate::textos::tr("No se puede estandarizar").into(),crate::textos::tr("Elige una columna con al menos dos valores válidos distintos.").into(),paso.and_then(|p| editar(p,"accion.editar_paso"))),
        "MULTI_TARGET" | "NEIGHBORS_K" | "CHOOSE_UNIT" | "AMBIGUOUS_KEY" | "NO_PAIRS" | "INVALID_PAIR_KEY" | "BINARY_TARGET" | "COLLINEAR" | "MODEL_COLUMNS" | "CONSTANT_INPUT" | "MODEL_TOO_FEW" | "MODEL_LIMIT" | "DOMAIN_ERROR" => (
            crate::textos::tr("Revisa las variables").into(),
            match diag.code.as_str() {
                "BINARY_TARGET" => crate::textos::tr("El objetivo debe contener las clases 0 y 1 en entrenamiento.").into(),
                "COLLINEAR" => crate::textos::tr("Una entrada se puede reconstruir con las otras. Quita una de las variables redundantes.").into(),
                "CHOOSE_UNIT"=>crate::textos::tr("Elige la unidad común para comparar la misma medida en ambas ramas.").into(),
                "AMBIGUOUS_KEY"=>crate::textos::tr("Hay varias filas con la misma clave. Filtra cada rama hasta tener una fila por clave.").into(),
                "NO_PAIRS"=>crate::textos::tr("No hay claves coincidentes. Revisa los filtros y la unidad.").into(),
                "INVALID_PAIR_KEY"=>crate::textos::tr("Elige una clave numérica común, como el año.").into(),
                "MULTI_TARGET"=>crate::textos::tr("Elige de 3 a 16 clases y comprueba que todas estén presentes en entrenamiento.").into(),
                "NEIGHBORS_K"=>crate::textos::tr("Elige tantos vecinos como filas de entrenamiento o menos.").into(),
                "MODEL_COLUMNS" => crate::textos::tr("Elige columnas distintas para X e Y.").into(),
                "CONSTANT_INPUT" => crate::textos::tr("X debe variar en los datos de entrenamiento.").into(),
                "MODEL_TOO_FEW" => {
                    crate::textos::tr("Usa al menos 10 filas completas y más filas de entrenamiento que predictores.").into()
                }
                "MODEL_LIMIT" => {
                    crate::textos::tr("Filtra los datos hasta 4096 filas de entrenamiento para este modelo.").into()
                }
                _ => if crate::textos::ingles(){format!("The root requires non-negative values and the logarithm positive values. {}",
                    ubicacion(diag)
                )}else{format!(
                    "La raíz requiere valores no negativos y el logaritmo valores positivos. {}",
                    ubicacion(diag)
                )},
            },
            paso.and_then(|p| editar(p, "accion.editar_paso")),
        ),
        "UNKNOWN_COLUMN" => (
            t("error.columna_desconocida.titulo").to_owned(),
            tf("error.columna_desconocida.detalle", &[("paso", &nombre)]),
            paso.and_then(|p| editar(p, "accion.elegir_columna")),
        ),
        "DUPLICATE_COLUMN" => (
            t("error.columna_duplicada.titulo").to_owned(),
            tf("error.columna_duplicada.detalle", &[("paso", &nombre)]),
            paso.and_then(|p| editar(p, "accion.renombrar")),
        ),
        "TYPE_MISMATCH" => (
            t("error.tipo.titulo").to_owned(),
            tf("error.tipo.detalle", &[("paso", &nombre)]),
            paso.and_then(|p| editar(p, "accion.editar_paso")),
        ),
        "CYCLE" => (
            t("error.ciclo.titulo").to_owned(),
            t("error.ciclo.detalle").to_owned(),
            paso.and_then(|p| editar(p, "accion.reconectar")),
        ),
        "INVALID_GRAPH" => (
            t("error.grafo.titulo").to_owned(),
            t("error.grafo.detalle").to_owned(),
            paso.and_then(|p| editar(p, "accion.editar_paso")),
        ),
        "VERSION_UNSUPPORTED" => (
            t("error.version.titulo").to_owned(),
            t("error.version.detalle").to_owned(),
            None,
        ),
        "INVALID_CSV" => (
            t("error.csv.titulo").to_owned(),
            t("error.csv.detalle").to_owned(),
            Some((t("accion.elegir_archivo").to_owned(), Accion::ElegirArchivo)),
        ),
        "SOURCE_UNAVAILABLE" => (
            t("error.fuente.titulo").to_owned(),
            t("error.fuente.detalle").to_owned(),
            Some((t("accion.elegir_archivo").to_owned(), Accion::ElegirArchivo)),
        ),
        code @ ("COX_FIT"|"COX_SIZE"|"SURVIVAL_CODE"|"SURVIVAL_VARIANCE"|"SURVIVAL_GROUPS"|"SURVIVAL_EMPTY")=>(crate::supervivencia::family().into(),crate::supervivencia::error(code).into(),paso.and_then(|p|editar(p,"accion.editar_paso"))),
"NON_NUMERIC"=>(crate::textos::tr("Esta variable contiene texto").into(),crate::textos::tr("Elige una variable numérica para calcular o usa Filtrar filas para seleccionar una categoría.").into(),paso.and_then(|p|editar(p,"accion.editar_paso"))),
        "ZERO_VARIANCE" => (
            crate::textos::tr("La correlación no está definida").into(),
            crate::textos::tr("Una variable es constante en las filas con ambos valores. Elige otra variable o revisa los filtros.").into(),
            paso.and_then(|p| editar(p, "accion.editar_paso")),
        ),
        "INSUFFICIENT_VALUES" => (
            crate::textos::tr("Faltan datos para calcular el resultado").into(),
            crate::textos::tr("Comprueba los valores ausentes y los filtros de entrada.").into(),
            paso.and_then(|p| editar(p, "accion.editar_paso")),
        ),
        "NUMERIC_OVERFLOW" => (
            t("error.desbordamiento.titulo").to_owned(),
            tf("error.desbordamiento.detalle", &[("paso", &nombre)]),
            paso.and_then(|p| editar(p, "accion.editar_paso")),
        ),
        "MATCH_DUPLICATE"=>("ID".into(),crate::preparar::tr("Hay varias coincidencias para un ID. Permite varias filas si quieres conservarlas todas.","Multiple matches for an ID. Allow multiple rows to keep all matches.").into(),None),
        "NO_MATCHES"=>("ID".into(),crate::preparar::tr("No hay coincidencias. Comprueba las claves y los ceros iniciales.","No matches. Check keys and leading zeros.").into(),None),
        "UNCORRECTED"=>("123".into(),crate::preparar::tr("Quedan textos sin corregir.","Some text remains uncorrected.").into(),None),
        "RESOURCE_LIMIT" => (
            t("error.recursos.titulo").to_owned(),
            t("error.recursos.detalle").to_owned(),
            Some((t("accion.reintentar").to_owned(), Accion::Reintentar)),
        ),
        _ => (
            t("error.generico.titulo").to_owned(),
            t("error.generico.detalle").to_owned(),
            paso.and_then(|p| editar(p, "accion.editar_paso")),
        ),
    };
    let detalle = if lugar.is_empty() {
        detalle
    } else {
        format!("{detalle} ({lugar})")
    };
    Mensaje {
        titulo,
        detalle,
        codigo: diag.code.clone(),
        accion,
    }
}
