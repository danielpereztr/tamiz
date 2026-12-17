//! Textos visibles externalizados.
//!
//! Los textos viven en `textos/es.txt` (interfaz) y `textos/fichas_es.txt`
//! (fichas «¿Qué hace?» de cada operación), con formato `clave = valor`. Las
//! variables se escriben `{nombre}`. Una clave ausente se muestra tal cual
//! para que el fallo sea visible y no rompa la interfaz.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const ES: &str = include_str!("../textos/es.txt");
const FICHAS: &str = include_str!("../textos/fichas_es.txt");

fn tabla() -> &'static HashMap<&'static str, &'static str> {
    static TABLA: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TABLA.get_or_init(|| {
        let mut mapa = HashMap::new();
        for (nombre, fuente) in [("es.txt", ES), ("fichas_es.txt", FICHAS)] {
            analizar(fuente, &mut mapa).unwrap_or_else(|e| panic!("textos/{nombre}: {e}"));
        }
        mapa
    })
}

fn analizar(
    fuente: &'static str,
    mapa: &mut HashMap<&'static str, &'static str>,
) -> Result<(), String> {
    for (n, linea) in fuente.lines().enumerate() {
        let linea = linea.trim();
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        let (clave, valor) = linea
            .split_once('=')
            .ok_or_else(|| format!("línea {} sin '='", n + 1))?;
        if mapa.insert(clave.trim(), valor.trim()).is_some() {
            return Err(format!("clave repetida {}", clave.trim()));
        }
    }
    Ok(())
}

/// ¿Existe texto para `clave`?
pub fn existe(clave: &str) -> bool {
    tabla().contains_key(clave)
}

/// Texto para `clave`. Si falta, devuelve la propia clave (una sola copia por
/// clave, para no crecer en cada fotograma).
pub fn t(clave: &str) -> &'static str {
    if let Some(texto) = tabla().get(clave) {
        return tr(texto);
    }
    static FALTAN: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let mut faltan = FALTAN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    faltan
        .entry(clave.to_owned())
        .or_insert_with(|| Box::leak(clave.to_owned().into_boxed_str()))
}

/// Texto para `clave` con variables sustituidas.
pub fn tf(clave: &str, variables: &[(&str, &str)]) -> String {
    let mut texto = t(clave).to_owned();
    for (nombre, valor) in variables {
        texto = texto.replace(&format!("{{{nombre}}}"), valor);
    }
    texto
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_archivo_se_analiza() {
        let mut mapa = HashMap::new();
        analizar(ES, &mut mapa).unwrap();
        analizar(FICHAS, &mut mapa).unwrap();
        assert_eq!(tf("prueba.variables", &[("n", "3")]), "3 de 3");
    }

    /// Toda clave usada en el código existe en el archivo de textos.
    #[test]
    fn todas_las_claves_existen() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut faltan = Vec::new();
        for entrada in std::fs::read_dir(dir).unwrap() {
            let ruta = entrada.unwrap().path();
            if ruta.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let codigo = std::fs::read_to_string(&ruta).unwrap();
            for patron in ["t(\"", "tf(\""] {
                for (i, _) in codigo.match_indices(patron) {
                    let antes = codigo[..i].chars().last();
                    if antes.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let resto = &codigo[i + patron.len()..];
                    let clave = &resto[..resto.find('"').unwrap()];
                    if !tabla().contains_key(clave) {
                        faltan.push(format!("{}: {clave}", ruta.display()));
                    }
                }
            }
        }
        assert!(
            faltan.is_empty(),
            "claves sin texto:\n{}",
            faltan.join("\n")
        );
    }
}

thread_local! {static EN:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub fn ingles() -> bool {
    EN.get()
}
pub(crate) fn preferencia() -> Option<std::path::PathBuf> {
    Some(
        std::env::var_os("XDG_CONFIG_HOME")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            })?
            .join("tamiz/language"),
    )
}
pub fn iniciar() {
    EN.set(
        preferencia()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .as_deref()
            == Some("en"),
    )
}
pub fn alternar() {
    EN.set(!ingles());
    if !cfg!(test)
        && let Some(p) = preferencia()
    {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(p, if ingles() { "en" } else { "es" });
    }
}
pub fn tr(es: &'static str) -> &'static str {
    static ENGLISH: OnceLock<HashMap<String, String>> = OnceLock::new();
    if !ingles() {
        return es;
    }
    ENGLISH
        .get_or_init(|| {
            serde_json::from_str(include_str!("../textos/en.json")).expect("English dictionary")
        })
        .get(es)
        .map_or(es, String::as_str)
}

#[test]
fn traducciones_conservan_los_campos() {
    let en: HashMap<String, String> =
        serde_json::from_str(include_str!("../textos/en.json")).unwrap();
    let campos = |s: &str| {
        s.split('{')
            .skip(1)
            .map(|p| p.split('}').next().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    for (key, value) in tabla() {
        let text = en.get(*value).unwrap_or_else(|| panic!("{key}"));
        assert!(!text.is_empty());
        assert_eq!(campos(value), campos(text), "{key}");
        if key.contains(".paso.") {
            assert_eq!(
                value.split('|').take(2).collect::<Vec<_>>(),
                text.split('|').take(2).collect::<Vec<_>>(),
                "{key}"
            );
        }
    }
}
