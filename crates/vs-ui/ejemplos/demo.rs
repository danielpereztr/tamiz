//! Demostración de la interfaz con el motor simulado y datos sintéticos.
//!
//! `cargo run -p vs-ui --example demo --locked`
//!
//! El simulado responde con los ejemplos de `contract/` (umbrales 4, 6 y 10,
//! media sin filtro). Para usar el motor real, arrancar `vs-desktop`.
//! Este ejemplo no forma parte del binario de distribución.

#[path = "../src/simulado.rs"]
mod simulado;

fn main() -> Result<(), String> {
    let csv = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/scores.csv");
    vs_ui::run_con(
        vs_ui::Opciones {
            abrir_al_inicio: Some(csv.into()),
            pregunta: Some(
                "¿Cuál es la puntuación media si cada acierto vale dos puntos y excluimos los valores inferiores a 4 puntos?"
                    .into(),
            ),
            ..Default::default()
        },
        simulado::Simulado::demo,
    )
}
