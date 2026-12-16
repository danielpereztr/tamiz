//! Presentación de números y explicaciones.
//!
//! Aquí no se calcula ningún resultado estadístico: las explicaciones se
//! componen con valores que ya devolvió el motor (celdas de una página y
//! `sum`, `n`, `value` del paso) y con los parámetros del documento.

use crate::textos::t;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Formato {
    /// Coma decimal (convención española). Con `false`, punto.
    pub coma: bool,
    /// Decimales máximos al presentar. Se eliminan ceros finales.
    pub decimales: usize,
}

impl Default for Formato {
    fn default() -> Self {
        Self {
            coma: !crate::textos::ingles(),
            decimales: 6,
        }
    }
}

impl Formato {
    pub fn compacto(&self, x: f64) -> String {
        let normal = self.numero(x);
        if normal.chars().count() <= 12 || !x.is_finite() {
            return normal;
        }
        let breve = format!("{x:.4e}").replace('-', "−");
        if self.coma {
            breve.replace('.', ",")
        } else {
            breve
        }
    }

    pub fn numero(&self, x: f64) -> String {
        if !x.is_finite() {
            return t("valor.no_finito").to_owned();
        }
        let mut texto = format!("{x:.*}", self.decimales);
        if texto.contains('.') {
            let recortado = texto.trim_end_matches('0').trim_end_matches('.');
            texto = recortado.to_owned();
        }
        if x != 0.0 && matches!(texto.as_str(), "0" | "-0") {
            texto = format!("{x:e}");
        } else if texto == "-0" {
            texto = "0".into();
        }
        if self.coma {
            texto = texto.replace('.', ",");
        }
        texto.replace('-', "−")
    }

    pub fn celda(&self, x: Option<f64>) -> String {
        x.map_or_else(|| t("valor.ausente").to_owned(), |v| self.numero(v))
    }

    /// Representación exacta para editar (sin perder precisión).
    pub fn editable(&self, x: f64) -> String {
        let texto = format!("{x}");
        if self.coma {
            texto.replace('.', ",")
        } else {
            texto
        }
    }
}

/// Interpreta un número escrito por la persona. Acepta coma o punto decimal
/// y signo menos tipográfico. Rechaza no finitos.
pub fn parsear_numero(texto: &str) -> Option<f64> {
    let limpio: String = texto
        .trim()
        .chars()
        .map(|c| match c {
            ',' => '.',
            '−' => '-',
            otro => otro,
        })
        .collect();
    vs_contract::finite_number(&limpio)
}

/// «3 × 2 = 6» para una fila de un paso Calcular. `derecha` es la celda del
/// segundo operando o la constante; `salida` es la celda que devolvió el motor.
pub fn explicar_calculo(
    f: &Formato,
    entrada: Option<f64>,
    simbolo: &str,
    derecha: Option<f64>,
    salida: Option<f64>,
) -> String {
    format!(
        "{} {simbolo} {} = {}",
        f.celda(entrada),
        f.celda(derecha),
        f.celda(salida)
    )
}

/// «6 ≥ 4» para una fila conservada por un filtro.
pub fn explicar_filtro(f: &Formato, valor: Option<f64>, simbolo: &str, umbral: f64) -> String {
    format!("{} {simbolo} {}", f.celda(valor), f.numero(umbral))
}

/// Sustitución de un punto de orden (R type 7) con los valores del motor:
/// «8» si cae en una posición exacta o «6 + 0,5 × (8 − 6) = 7» si interpola.
/// `valor` es el resultado que devolvió el motor; aquí no se opera.
pub fn explicar_orden(f: &Formato, punto: &vs_contract::OrderPoint, valor: Option<f64>) -> String {
    if punto.lower_position == punto.upper_position || punto.weight == 0.0 {
        return f.numero(punto.lower_value);
    }
    let base = format!(
        "{} + {} × ({} − {})",
        f.numero(punto.lower_value),
        f.numero(punto.weight),
        f.numero(punto.upper_value),
        f.numero(punto.lower_value)
    );
    match valor {
        Some(v) => format!("{base} = {}", f.numero(v)),
        None => base,
    }
}

/// Términos máximos que se enumeran en la explicación de la media.
pub const TERMINOS_VISIBLES: usize = 12;

/// «(4 + 6 + 8) / 3 = 18 / 3 = 6».
///
/// `valores` son los valores válidos visibles en la página de entrada.
/// Si no están todos (`completos == false`) se muestran como ejemplos y la
/// suma completa la aporta el motor.
pub fn explicar_media(
    f: &Formato,
    valores: &[f64],
    completos: bool,
    suma: f64,
    n: u64,
    media: f64,
) -> String {
    let n_txt = f.numero(n as f64);
    let resultado = format!("{} / {} = {}", f.numero(suma), n_txt, f.numero(media));
    if valores.is_empty() {
        return resultado;
    }
    let mostrar = valores.len().min(TERMINOS_VISIBLES);
    let mut terminos: Vec<String> = valores[..mostrar].iter().map(|v| f.numero(*v)).collect();
    if !completos || valores.len() > mostrar {
        terminos.push("…".into());
    }
    format!("({}) / {} = {}", terminos.join(" + "), n_txt, resultado)
}

/// Porcentajes sobre la matriz de validación (filas reales, columnas predichas).
pub(crate) fn clasificacion(
    [[tn, fp], [fn_, tp]]: [[usize; 2]; 2],
) -> [(&'static str, Option<f64>); 5] {
    let porcentaje = |n: usize, d: usize| (d > 0).then(|| 100.0 * n as f64 / d as f64);
    [
        (
            crate::textos::tr("Exactitud"),
            porcentaje(tn + tp, tn + tp + fp + fn_),
        ),
        (crate::textos::tr("Precisión"), porcentaje(tp, tp + fp)),
        (crate::textos::tr("Sensibilidad"), porcentaje(tp, tp + fn_)),
        (crate::textos::tr("Especificidad"), porcentaje(tn, tn + fp)),
        ("F1", porcentaje(2 * tp, 2 * tp + fp + fn_)),
    ]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn metricas_de_validacion() {
        let m = clasificacion([[16, 3], [1, 12]]);
        assert_eq!(m[3].1, Some(1600.0 / 19.0));
        assert_eq!(m[4].1, Some(2400.0 / 28.0));
        let m = clasificacion([[10, 0], [0, 0]]);
        assert_eq!(m[4].1, None);
        assert_eq!(m[3].1, Some(100.0));
    }

    #[test]
    fn valores_pequenos_y_entradas_ambiguas() {
        let f = Formato::default();
        assert_eq!(f.numero(-1.25e-10), "−1,25e−10");
        assert_eq!(parsear_numero(&f.numero(-1.25e-10)), Some(-1.25e-10));
        assert_eq!(parsear_numero("1 2"), None);
        assert_eq!(parsear_numero("1e-999"), None);
        assert_eq!(parsear_numero("0e-999"), Some(0.0));
    }

    #[test]
    fn numeros_en_espanol() {
        let f = Formato::default();
        assert_eq!(f.numero(6.0), "6");
        assert_eq!(f.numero(6.5), "6,5");
        assert_eq!(f.numero(-0.25), "−0,25");
        assert_eq!(f.numero(1.0 / 3.0), "0,333333");
        assert_eq!(f.numero(-0.0), "0");
        assert_eq!(
            Formato {
                coma: false,
                decimales: 2
            }
            .numero(2.345),
            "2.35"
        );
        assert_eq!(f.celda(None), t("valor.ausente"));
        assert_eq!(f.editable(0.1), "0,1");
    }

    #[test]
    fn lectura_de_numeros() {
        assert_eq!(parsear_numero("4"), Some(4.0));
        assert_eq!(parsear_numero(" 4,5 "), Some(4.5));
        assert_eq!(parsear_numero("−2"), Some(-2.0));
        assert_eq!(parsear_numero("1e3"), Some(1000.0));
        assert_eq!(parsear_numero("inf"), None);
        assert_eq!(parsear_numero("NaN"), None);
        assert_eq!(parsear_numero(""), None);
        assert_eq!(parsear_numero("abc"), None);
    }

    #[test]
    fn explicaciones_con_valores_del_motor() {
        let f = Formato::default();
        assert_eq!(
            explicar_calculo(&f, Some(3.0), "×", Some(2.0), Some(6.0)),
            "3 × 2 = 6"
        );
        assert_eq!(
            explicar_calculo(&f, None, "×", Some(2.0), None),
            format!("{0} × 2 = {0}", t("valor.ausente"))
        );
        assert_eq!(explicar_filtro(&f, Some(6.0), "≥", 4.0), "6 ≥ 4");
        let centro = vs_contract::OrderPoint {
            lower_position: 5,
            upper_position: 6,
            lower_value: 6.0,
            upper_value: 8.0,
            weight: 0.5,
        };
        assert_eq!(
            explicar_orden(&f, &centro, Some(7.0)),
            "6 + 0,5 × (8 − 6) = 7"
        );
        assert_eq!(
            explicar_media(&f, &[4.0, 6.0, 8.0], true, 18.0, 3, 6.0),
            "(4 + 6 + 8) / 3 = 18 / 3 = 6"
        );
        assert_eq!(
            explicar_media(&f, &[4.0, 6.0], false, 18.0, 3, 6.0),
            "(4 + 6 + …) / 3 = 18 / 3 = 6"
        );
    }
}
