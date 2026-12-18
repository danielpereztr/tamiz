//! Biblioteca de operaciones: el catálogo tipado del contrato
//! (`vs_contract::OPERATIONS`) más los textos de vs-ui (nombre, pregunta,
//! sinónimos y ficha «¿Qué hace?»). El catálogo decide qué existe, sus
//! categorías y entradas; aquí solo se traduce y se presenta.

use crate::documento::{Condicion, Medida, Operacion, Operando};
use crate::formato::Formato;
use crate::textos::{existe, t, tf};
use vs_contract as c;

/// Campos obligatorios de cada ficha (los comprueba una prueba).
#[cfg(test)]
pub const CAMPOS: [&str; 12] = [
    "nombre",
    "pregunta",
    "resumen",
    "sinonimos",
    "significado",
    "entrada",
    "salida",
    "ejemplo",
    "ausentes",
    "limite",
    "formula",
    "supuestos",
];

/// Categorías de la biblioteca, en el orden en que se muestran.
pub const CATEGORIAS: [c::Category; 3] = [
    c::Category::Transform,
    c::Category::Filter,
    c::Category::Summary,
];

pub fn spec(id: &str) -> Option<&'static c::OperationSpec> {
    c::OPERATIONS.iter().find(|s| s.id == id)
}

/// Texto de un campo de la ficha de `id`, a partir del `help_key` del catálogo.
pub fn campo(id: &str, nombre: &str) -> &'static str {
    let base = spec(id).map_or_else(|| format!("operation.{id}"), |s| s.help_key.to_owned());
    t(&format!("{base}.{nombre}"))
}

pub fn nombre(id: &str) -> &'static str {
    campo(id, "nombre")
}

/// Operaciones que se añaden sobre una tabla (todas salvo la fuente).
pub fn biblioteca() -> impl Iterator<Item = &'static c::OperationSpec> {
    c::OPERATIONS.iter().filter(|s| s.table_input)
}

pub fn clave_categoria(categoria: c::Category) -> &'static str {
    match categoria {
        c::Category::Data => "categoria.datos",
        c::Category::Transform => "categoria.transformar",
        c::Category::Filter => "categoria.filtrar",
        c::Category::Summary => "categoria.resumir",
    }
}

pub fn clave_categoria_ayuda(categoria: c::Category) -> &'static str {
    match categoria {
        c::Category::Data => "categoria.datos.ayuda",
        c::Category::Transform => "categoria.transformar.ayuda",
        c::Category::Filter => "categoria.filtrar.ayuda",
        c::Category::Summary => "categoria.resumir.ayuda",
    }
}

/// Minúsculas y sin tildes, para buscar «media» con «Média» o «promedio».
pub fn normalizar(texto: &str) -> String {
    texto
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            otro => otro,
        })
        .collect()
}

/// Cada palabra buscada debe empezar alguna palabra del corpus.
pub fn coincide_texto(filtro: &str, corpus: &str) -> bool {
    let corpus = normalizar(corpus);
    let palabras: Vec<&str> = corpus
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect();
    normalizar(filtro)
        .split_whitespace()
        .all(|q| palabras.iter().any(|p| p.starts_with(q)))
}

/// Búsqueda por nombre, pregunta, resumen y sinónimos.
pub fn coincide(filtro: &str, id: &str) -> bool {
    let corpus = ["nombre", "pregunta", "resumen", "sinonimos"]
        .map(|k| campo(id, k))
        .join(" ");
    coincide_texto(filtro, &corpus)
}

/// Un paso del ejemplo interactivo de una ficha. Los valores son texto
/// escrito a mano: la interfaz nunca opera con ellos.
#[derive(Debug, Clone, PartialEq)]
pub struct PasoEjemplo {
    pub valores: Vec<&'static str>,
    pub resaltados: Vec<usize>,
    pub texto: &'static str,
}

pub fn pasos_ejemplo(id: &str) -> Vec<PasoEjemplo> {
    let base = spec(id).map_or_else(|| format!("operation.{id}"), |s| s.help_key.to_owned());
    (1..)
        .map(|n| format!("{base}.paso.{n}"))
        .take_while(|k| existe(k))
        .filter_map(|k| {
            let mut partes = t(&k).splitn(3, '|');
            let valores = partes.next()?.split_whitespace().collect();
            let resaltados = partes
                .next()?
                .split_whitespace()
                .filter_map(|i| i.parse().ok())
                .collect();
            let texto = partes.next()?.trim();
            Some(PasoEjemplo {
                valores,
                resaltados,
                texto,
            })
        })
        .collect()
}

// ── Símbolos y nombres de operadores ────────────────────────────────────

pub fn simbolo_aritmetica(op: c::Arithmetic) -> &'static str {
    match op {
        c::Arithmetic::Add => "+",
        c::Arithmetic::Subtract => "−",
        c::Arithmetic::Multiply => "×",
        c::Arithmetic::Divide => "/",
        // Operadores del contrato en curso (aún no se ofrecen en el inspector).
        c::Arithmetic::Standardize => "z",
        c::Arithmetic::Rank => "rango",
        c::Arithmetic::MovingAverage { .. } => crate::textos::tr("media móvil"),
        c::Arithmetic::Square => "cuadrado",
        c::Arithmetic::Sqrt => "raíz",
        c::Arithmetic::Log => "ln",
        c::Arithmetic::Abs => "abs",
        c::Arithmetic::Logistic { .. } => "logit",
        c::Arithmetic::Deep { .. } => crate::textos::tr("2 capas"),
        c::Arithmetic::Multinomial => "multinomial",
        c::Arithmetic::Ridge { .. } => "ridge",
        c::Arithmetic::Neighbors { .. } => "k-NN",
        c::Arithmetic::Linear => crate::textos::tr("modelo lineal"),
        c::Arithmetic::Neural { .. } => crate::textos::tr("red neuronal"),
    }
}

pub fn nombre_aritmetica(op: c::Arithmetic) -> &'static str {
    match op {
        c::Arithmetic::Add => t("operador.sumar"),
        c::Arithmetic::Subtract => t("operador.restar"),
        c::Arithmetic::Multiply => t("operador.multiplicar"),
        c::Arithmetic::Divide => t("operador.dividir"),
        c::Arithmetic::Standardize => crate::textos::tr("Estandarizar"),
        c::Arithmetic::Rank => crate::textos::tr("Asignar rangos"),
        c::Arithmetic::MovingAverage { .. } => crate::textos::tr("Media móvil"),
        c::Arithmetic::Square => t("operador.cuadrado"),
        c::Arithmetic::Sqrt => t("operador.raiz"),
        c::Arithmetic::Log => t("operador.log"),
        c::Arithmetic::Abs => t("operador.abs"),
        c::Arithmetic::Logistic { .. } => crate::textos::tr("Regresión logística"),
        c::Arithmetic::Multinomial => crate::textos::tr("Regresión multinomial"),
        c::Arithmetic::Ridge { .. } => crate::textos::tr("Regresión ridge"),
        c::Arithmetic::Neighbors { .. } => crate::textos::tr("Vecinos más cercanos"),
        c::Arithmetic::Deep { .. } => t("operador.neuronal"),
        c::Arithmetic::Linear => t("operador.lineal"),
        c::Arithmetic::Neural { .. } => t("operador.neuronal"),
    }
}

pub fn simbolo_comparacion(op: c::Comparison) -> &'static str {
    match op {
        c::Comparison::Eq => "=",
        c::Comparison::Ne => "≠",
        c::Comparison::Lt => "<",
        c::Comparison::Le => "≤",
        c::Comparison::Gt => ">",
        c::Comparison::Ge => "≥",
    }
}

pub fn nombre_comparacion(op: c::Comparison) -> &'static str {
    match op {
        c::Comparison::Eq => t("operador.igual"),
        c::Comparison::Ne => t("operador.distinto"),
        c::Comparison::Lt => t("operador.menor"),
        c::Comparison::Le => t("operador.menor_igual"),
        c::Comparison::Gt => t("operador.mayor"),
        c::Comparison::Ge => t("operador.mayor_igual"),
    }
}

/// Comparación contraria, para explicar por qué se descarta una fila.
pub fn contraria(op: c::Comparison) -> c::Comparison {
    match op {
        c::Comparison::Eq => c::Comparison::Ne,
        c::Comparison::Ne => c::Comparison::Eq,
        c::Comparison::Lt => c::Comparison::Ge,
        c::Comparison::Le => c::Comparison::Gt,
        c::Comparison::Gt => c::Comparison::Le,
        c::Comparison::Ge => c::Comparison::Lt,
    }
}

// ── Textos de pasos ─────────────────────────────────────────────────────

/// Nombre visible de una medida, con su parámetro si lo tiene.
pub fn nombre_medida(medida: Medida, f: &Formato) -> String {
    match medida {
        Medida::Estadistico(c::Statistic::Percentile { percent }) => {
            tf("medida.percentil", &[("p", &f.numero(percent))])
        }
        Medida::Estadistico(
            c::Statistic::Variance { population: true }
            | c::Statistic::StandardDeviation { population: true },
        ) => tf("medida.poblacional", &[("medida", nombre(medida.id()))]),
        otra => nombre(otra.id()).to_owned(),
    }
}

/// Título de la tarjeta de un paso.
pub fn titulo_paso(op: &Operacion, f: &Formato) -> String {
    match op {
        Operacion::Supervivencia(q) => {
            crate::supervivencia::title(crate::supervivencia::key(q)).into()
        }
        Operacion::Contraste(q) => crate::contrastes::nombre(q.kind).into(),
        Operacion::Tabla { .. } | Operacion::Par { .. } => nombre(op.id_catalogo()).to_owned(),
        Operacion::Fuente => nombre("source").to_owned(),
        Operacion::Calcular { operador, .. } if operador.is_model() || operador.is_unary() => {
            nombre_aritmetica(*operador).to_owned()
        }
        Operacion::Calcular { nombre, .. } => tf("tarjeta.calcular", &[("nombre", nombre)]),
        Operacion::Categoria { .. } | Operacion::Filtrar { .. } => {
            self::nombre("filter").to_owned()
        }
        Operacion::Resumir { medida, .. } => nombre_medida(*medida, f),
    }
}

/// Condición de un filtro en notación compacta.
pub fn texto_condicion(columna: &str, condicion: Condicion, f: &Formato) -> String {
    match condicion {
        Condicion::Comparar(op, n) => {
            format!("{columna} {} {}", simbolo_comparacion(op), f.numero(n))
        }
        Condicion::Entre(a, b) => format!("{} ≤ {columna} ≤ {}", f.numero(a), f.numero(b)),
        Condicion::Presente => tf("condicion.presente", &[("columna", columna)]),
        Condicion::Ausente => tf("condicion.ausente", &[("columna", columna)]),
    }
}

/// Por qué una fila con dato no pasa el filtro («puntos < 4»).
pub fn texto_no_cumple(columna: &str, condicion: Condicion, f: &Formato) -> String {
    match condicion {
        Condicion::Comparar(op, n) => {
            texto_condicion(columna, Condicion::Comparar(contraria(op), n), f)
        }
        Condicion::Entre(a, b) => tf(
            "condicion.fuera",
            &[
                ("columna", columna),
                ("a", &f.numero(a)),
                ("b", &f.numero(b)),
            ],
        ),
        Condicion::Presente => texto_condicion(columna, Condicion::Ausente, f),
        Condicion::Ausente => texto_condicion(columna, Condicion::Presente, f),
    }
}

/// Parámetros de un paso en una línea (tarjeta, lista y lector de pantalla).
pub fn expresion(op: &Operacion, f: &Formato) -> String {
    match op {
        Operacion::Tabla { columnas, .. } => columnas.join(", "),
        Operacion::Supervivencia(q) => format!(
            "{}({})",
            crate::supervivencia::key(q),
            q.columns().join(", ")
        ),
        Operacion::Contraste(q) => crate::contrastes::descripcion(q),
        Operacion::Par { x, y, .. } => format!("{x} · {y}"),
        Operacion::Fuente => String::new(),
        Operacion::Calcular {
            columna,
            operador,
            operando,
            nombre,
        } => {
            if let c::Arithmetic::MovingAverage { window } = operador {
                return if crate::textos::ingles() {
                    format!("{nombre} = moving average ({columna}, {window})")
                } else {
                    format!("{nombre} = media móvil({columna}, {window})")
                };
            }
            if operador.is_unary() {
                return if crate::textos::ingles() {
                    format!("{nombre} = {} ({columna})", nombre_aritmetica(*operador))
                } else {
                    format!("{nombre} = {}({columna})", nombre_aritmetica(*operador))
                };
            }
            let derecha = match operando {
                Operando::Numero(n) => f.numero(*n),
                Operando::Columna(otra) => otra.clone(),
                Operando::Modelo {
                    objetivo, extras, ..
                } => {
                    let variables = std::iter::once(columna.as_str())
                        .chain(extras.iter().map(String::as_str))
                        .collect::<Vec<_>>()
                        .join(", ");
                    return if crate::textos::ingles() {
                        format!("{objetivo} from {variables} · {nombre}")
                    } else {
                        format!("{objetivo} según {variables} · {nombre}")
                    };
                }
            };
            if operador.is_model() {
                return if crate::textos::ingles() {
                    format!("{derecha} from {columna} · {nombre}")
                } else {
                    format!("{derecha} según {columna} · {nombre}")
                };
            }
            format!(
                "{nombre} = {columna} {} {derecha}",
                simbolo_aritmetica(*operador)
            )
        }
        Operacion::Categoria { columna, valor } => format!("{columna} = {valor}"),
        Operacion::Filtrar { columna, condicion } => texto_condicion(columna, *condicion, f),
        Operacion::Resumir { columna, medida } => tf(
            "resumen.medida",
            &[
                ("medida", &nombre_medida(*medida, f).to_lowercase()),
                ("columna", columna),
            ],
        ),
    }
}

pub const MODELOS: &[(&str, c::Arithmetic, &str)] = &[
    (
        "linear",
        c::Arithmetic::Linear,
        "Estima un valor y examina los coeficientes.",
    ),
    (
        "logistic",
        c::Arithmetic::Logistic { threshold: 50 },
        "Estima la probabilidad de la clase 1 frente a 0.",
    ),
    (
        "multinomial",
        c::Arithmetic::Multinomial,
        "Predice una de tres o más categorías.",
    ),
    (
        "ridge",
        c::Arithmetic::Ridge { lambda: 1 },
        "Reduce el peso de predictoras correlacionadas.",
    ),
    (
        "neural",
        c::Arithmetic::Neural {
            hidden: 6,
            epochs: 150,
        },
        "Predice un valor con una o dos capas ocultas.",
    ),
    (
        "neighbors",
        c::Arithmetic::Neighbors { k: 5 },
        "Promedia los casos más parecidos (k-NN).",
    ),
];

pub fn familia(op: c::Arithmetic) -> (&'static str, eframe::egui::Color32, crate::iconos::Icono) {
    use crate::iconos::Icono;
    use eframe::egui::Color32;
    match op {
        c::Arithmetic::Neural { .. } | c::Arithmetic::Deep { .. } => (
            crate::textos::tr("Redes neuronales"),
            crate::tema::tono(Color32::from_rgb(16, 111, 113)),
            Icono::Lienzo,
        ),
        c::Arithmetic::Neighbors { .. } => (
            crate::textos::tr("Otros modelos"),
            crate::tema::tono(Color32::from_rgb(173, 78, 23)),
            Icono::Dispersion,
        ),
        _ => (
            crate::textos::tr("Regresión"),
            crate::tema::tono(Color32::from_rgb(116, 64, 174)),
            Icono::Formula,
        ),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Cada operación del catálogo tiene ficha completa y ejemplo coherente.
    #[test]
    fn todas_las_operaciones_tienen_ficha() {
        let mut faltan = Vec::new();
        for spec in c::OPERATIONS {
            for campo_ in CAMPOS {
                let clave = format!("{}.{campo_}", spec.help_key);
                if !existe(&clave) || t(&clave).trim().is_empty() {
                    faltan.push(clave);
                }
            }
            let pasos = pasos_ejemplo(spec.id);
            if pasos.is_empty() {
                faltan.push(format!("{}.paso.1", spec.help_key));
            }
            for (n, p) in pasos.iter().enumerate() {
                assert!(!p.texto.is_empty(), "{} paso {}", spec.id, n + 1);
                assert!(
                    p.resaltados.iter().all(|i| *i < p.valores.len()),
                    "{} paso {}: resaltado fuera de rango",
                    spec.id,
                    n + 1
                );
            }
        }
        assert!(
            faltan.is_empty(),
            "fichas incompletas:\n{}",
            faltan.join("\n")
        );
        for cat in CATEGORIAS {
            assert!(existe(clave_categoria(cat)));
            assert!(existe(clave_categoria_ayuda(cat)));
        }
    }

    #[test]
    fn busqueda_por_nombre_pregunta_y_sinonimo() {
        assert!(coincide("promedio", "mean"));
        assert!(coincide("MEDIA", "mean"));
        assert!(coincide("", "mean"));
        assert!(coincide("multipl", "derive"));
        assert!(coincide("formula", "derive"));
        assert!(!coincide("promedio", "derive"));
        assert!(coincide("excluir", "filter"));
        // Por la pregunta de la ficha.
        assert!(coincide("centro", "median"));
        assert!(coincide("cuantos casos", "count_valid"));
        // Sin tildes.
        assert!(coincide("desviacion", "standard_deviation"));
    }

    #[test]
    fn expresiones_legibles() {
        let f = Formato::default();
        assert_eq!(
            expresion(&Operacion::calcular("aciertos", 2.0, "puntos"), &f),
            "puntos = aciertos × 2"
        );
        assert_eq!(
            expresion(&Operacion::filtrar("puntos", 4.0), &f),
            "puntos ≥ 4"
        );
        assert_eq!(
            expresion(&Operacion::media("puntos"), &f),
            "media de puntos"
        );
        let mediana = Operacion::Resumir {
            columna: "puntos".into(),
            medida: Medida::desde_id("median").unwrap(),
        };
        assert_eq!(expresion(&mediana, &f), "mediana de puntos");
        assert_eq!(
            texto_no_cumple("puntos", Condicion::Comparar(c::Comparison::Ge, 4.0), &f),
            "puntos < 4"
        );
    }
}
