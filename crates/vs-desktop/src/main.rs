#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::{process::ExitCode, sync::Arc, thread, time::Duration};
use vs_contract::{Command, Engine, EventKind, Request};
use vs_engine::LocalEngine;

fn demo() -> Result<(), String> {
    let mut engine = LocalEngine::new(Arc::new(|| {})).map_err(|error| error.to_string())?;
    let request: Request = serde_json::from_str(include_str!("../../../contract/request.json"))
        .map_err(|error| error.to_string())?;
    let commands = [
        Command::Import {
            path: vs_ui::ejemplo("scores.csv"),
        },
        Command::Evaluate(request.clone()),
        Command::Preview {
            request: Request {
                target: "f".into(),
                ..request
            },
            offset: 0,
            limit: 2,
        },
    ];
    for (index, command) in commands.into_iter().enumerate() {
        engine
            .submit(index as u64 + 1, command)
            .map_err(|error| format!("{error:?}"))?;
        loop {
            match engine.try_recv().map_err(|error| format!("{error:?}"))? {
                Some(event) => match event.kind {
                    EventKind::Failed(error) => return Err(format!("{error:?}")),
                    EventKind::Cancelled => return Err("Trabajo cancelado".into()),
                    EventKind::Completed(result) => {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&result)
                                .map_err(|error| error.to_string())?
                        );
                        break;
                    }
                    EventKind::Imported(_) | EventKind::Page(_) => {
                        println!("{:?}", event.kind);
                        break;
                    }
                    EventKind::Progress { .. } => {}
                    EventKind::Saved => return Err("Guardado inesperado".into()),
                },
                None => thread::sleep(Duration::from_millis(1)),
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    vs_ui::textos::iniciar();
    let argument = std::env::args_os().nth(1);
    if argument.as_deref().is_some_and(|v| v == "--mcp") {
        return if vs_ui::studio::serve().is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    if argument.as_deref().is_some_and(|v| v == "--version") {
        println!("Tamiz {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let result = if argument.as_deref().is_some_and(|arg| arg == "--demo") {
        demo()
    } else {
        let options = vs_ui::Opciones {
            abrir_al_inicio: argument.map(Into::into),
            exportar_csv: Some(Box::new(|ext| {
                rfd::FileDialog::new()
                    .set_title(vs_ui::textos::tr("Exportar nodo"))
                    .set_file_name(format!("resultado.{ext}"))
                    .add_filter(ext.to_uppercase(), &[ext])
                    .save_file()
            })),
            guardar_como: Some(Box::new(|| {
                rfd::FileDialog::new()
                    .set_title(vs_ui::textos::tr("Guardar proyecto con datos originales"))
                    .set_file_name("Analisis.tamiz")
                    .add_filter("Tamiz", &["tamiz"])
                    .save_file()
            })),
            selector_varios: Some(Box::new(|| {
                rfd::FileDialog::new()
                    .set_title(vs_ui::textos::tr("Abrir Excel, CSV o proyecto"))
                    .add_filter(
                        vs_ui::textos::tr("Excel, CSV y proyectos"),
                        &["csv", "xlsx", "xls", "xlsm", "xlsb", "tamiz", "vstats"],
                    )
                    .add_filter("Excel", &["xlsx", "xls", "xlsm", "xlsb"])
                    .add_filter("CSV", &["csv"])
                    .pick_files()
                    .unwrap_or_default()
            })),
            ..Default::default()
        };
        vs_ui::run_con(options, |wake| {
            Box::new(LocalEngine::new(wake).expect("No se pudo iniciar el trabajador estadístico"))
        })
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
