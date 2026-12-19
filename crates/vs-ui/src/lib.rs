//! Interfaz gráfica de Tamiz.
//!
//! El núcleo (documento, sesión, textos, errores y formato) no depende de
//! egui. La interfaz eframe se construye encima y nunca calcula resultados:
//! todo valor mostrado procede del motor recibido por inyección.

pub mod documento;
pub mod errores;
pub mod formato;
pub mod sesion;
pub mod textos;

use std::sync::Arc;
use vs_contract::Engine;

mod app;
mod biblioteca;
mod catalogo;
mod contrastes;
mod copiar;
mod datos;
mod excel;
mod ficha;
mod figura;
mod grafico;
mod iconos;
mod inspector;
mod lienzo;
mod proyecto;
pub mod studio;
mod supervivencia;
mod tabla;
mod tema;

#[cfg(test)]
mod pruebas_sesion;
#[cfg(test)]
mod pruebas_ui;
#[cfg(test)]
mod simulado;

pub use app::Opciones;

/// Abre la ventana principal con el motor que construye `create_engine`.
pub fn run(
    create_engine: impl FnOnce(Arc<dyn Fn() + Send + Sync>) -> Box<dyn Engine> + 'static,
) -> Result<(), String> {
    run_con(Opciones::default(), create_engine)
}

/// Como [`run`], con selector de archivos, CSV inicial o pregunta.
pub fn run_con(
    opciones: Opciones,
    create_engine: impl FnOnce(Arc<dyn Fn() + Send + Sync>) -> Box<dyn Engine> + 'static,
) -> Result<(), String> {
    let nativas = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Tamiz")
            .with_app_id("tamiz")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/ventana.png"))
                    .map_err(|e| e.to_string())?,
            )
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Tamiz",
        nativas,
        Box::new(move |cc| {
            tema::iniciar(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            let despertar: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx.request_repaint());
            let motor = create_engine(despertar);
            Ok(Box::new(app::App::nueva(motor, opciones)))
        }),
    )
    .map_err(|e| e.to_string())
}

/// En el paquete los CSV viajan junto al ejecutable. Cargo usa la copia del repositorio.
pub fn ejemplo(nombre: &str) -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(base) = exe.parent()
    {
        let local = base.join("ejemplos");
        if local.is_dir() {
            return local.join(nombre);
        }
    }
    let dir = if nombre == "scores.csv" {
        "contract"
    } else {
        "ejemplos"
    };
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(dir)
        .join(nombre)
}
mod preparar;
