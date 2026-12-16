//! NO SE COMPILA en vs-ui (no depende de vs-engine). Recorridos de la interfaz con el
//! LocalEngine real, verificados en una copia aislada (3 pruebas). Para ejecutarlo: añadir
//! `vs-engine` como dev-dependencia y `#[cfg(test)] mod pruebas_motor_real;` con #[path].
//! Sol puede adoptarlo en vs-desktop para la aceptación.

use crate::app::{App, Opciones};
use crate::documento::{Condicion, Medida, Operacion};
use crate::sesion::EstadoPaso;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::time::{Duration, Instant};
use vs_contract as c;

fn esperar(h: &mut Harness<'_, App>, hasta: impl Fn(&App) -> bool) {
    let inicio = Instant::now();
    while !hasta(h.state()) {
        assert!(inicio.elapsed() < Duration::from_secs(10), "tiempo agotado");
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn media(app: &App) -> Option<(f64, u64)> {
    app.doc
        .pasos
        .iter()
        .rev()
        .find_map(|p| match (&p.op, app.estado(&p.id)) {
            (op, EstadoPaso::Vigente(c::Step::Mean { value, n, .. })) if op.es_media() => {
                Some((value, n))
            }
            _ => None,
        })
}

fn abrir(ruta: &str) -> Harness<'static, App> {
    let ctx_wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(|| {});
    let motor = vs_engine::LocalEngine::new(ctx_wake).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            abrir_al_inicio: Some(ruta.into()),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_context_setup(crate::tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    esperar(&mut h, |a| {
        matches!(
            a.sesion.importacion,
            crate::sesion::Importacion::Revisar {
                ejemplos: Some(_),
                ..
            }
        )
    });
    h.get_by_label("Usar estos datos").click();
    esperar(&mut h, |a| a.doc.dataset.is_some());
    h
}

fn recorrido(ruta: &str) -> Harness<'static, App> {
    let mut h = abrir(ruta);
    let s = h.state().doc.fuente().unwrap().id.clone();
    let col = h.state().doc.dataset.as_ref().unwrap().columnas[1]
        .nombre
        .clone();
    h.state_mut().editar(|d| {
        let c = d
            .agregar(&s, Operacion::calcular(&col, 2.0, "puntos"))
            .unwrap();
        let f = d
            .agregar(&c, Operacion::filtrar("puntos", 4.0))
            .unwrap();
        d.agregar(&f, Operacion::media("puntos")).unwrap();
        d.agregar(&c, Operacion::media("puntos")).unwrap();
    });
    let f = h
        .state()
        .doc
        .pasos
        .iter()
        .find(|p| matches!(p.op, Operacion::Filtrar { .. }))
        .unwrap()
        .id
        .clone();
    h.state_mut().seleccionar(Some(f));
    h
}

#[test]
fn recorrido_con_el_motor_real() {
    let mut h = recorrido(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../contract/scores.csv"
    ));
    esperar(&mut h, |a| {
        a.doc
            .pasos
            .iter()
            .filter(|p| matches!(a.estado(&p.id), EstadoPaso::Vigente(_)))
            .count()
            == 5
    });
    let app = h.state();
    let medias: Vec<_> = app
        .doc
        .pasos
        .iter()
        .filter_map(|p| match app.estado(&p.id) {
            EstadoPaso::Vigente(c::Step::Mean { value, n, .. }) => Some((value, n)),
            _ => None,
        })
        .collect();
    assert!(
        medias.contains(&(6.0, 3)) && medias.contains(&(5.0, 4)),
        "{medias:?}"
    );
    esperar(&mut h, |a| {
        a.sesion.vista.as_ref().is_some_and(|v| v.pagina.total == 3)
    });
    // Umbral 10 → NO_VALID_VALUES y el filtro con 0 filas.
    let f = h.state().sel.clone().unwrap();
    h.state_mut().editar(|d| {
        if let Some(Operacion::Filtrar { condicion, .. }) = d.paso_mut(&f).map(|p| &mut p.op) {
            *condicion = Condicion::Comparar(c::Comparison::Ge, 10.0)
        }
    });
    esperar(&mut h, |a| {
        a.doc
            .pasos
            .iter()
            .any(|p| matches!(a.estado(&p.id), EstadoPaso::Error(_)))
    });
    let app = h.state();
    let m = app.doc.consumidores(&f)[0].clone();
    assert_eq!(
        app.sesion.fallo(&app.doc, &m).unwrap().error.code,
        "NO_VALID_VALUES"
    );
    esperar(&mut h, |a| {
        matches!(
            a.estado(&f),
            EstadoPaso::Vigente(c::Step::Filter { rows: 0, .. })
        )
    });
    if let Ok(dir) = std::env::var("VS_UI_CAPTURAS")
        && let Ok(img) = h.render()
    {
        img.save(format!("{dir}/20-motor-real-umbral-10.png"))
            .unwrap();
    }
}

#[test]
fn datos_distintos_del_ejemplo_con_el_motor_real() {
    let dir = std::env::temp_dir().join(format!("vs-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("otros.csv");
    std::fs::write(&ruta, "id,nota\n1,3\n2,\n3,5\n4,1\n5,2.5\n6,4\n").unwrap();
    let mut h = recorrido(ruta.to_str().unwrap());
    // nota×2 = 6, -, 10, 2, 5, 8 → ≥4: 6,10,5,8 → media 7.25 (n=4); sin filtro (6+10+2+5+8)/5 = 6.2
    esperar(&mut h, |a| {
        media(a).is_some()
            && a.doc
                .pasos
                .iter()
                .filter(|p| matches!(a.estado(&p.id), EstadoPaso::Vigente(_)))
                .count()
                == 5
    });
    let app = h.state();
    let medias: Vec<_> = app
        .doc
        .pasos
        .iter()
        .filter_map(|p| match app.estado(&p.id) {
            EstadoPaso::Vigente(c::Step::Mean { value, n, .. }) => Some((value, n)),
            _ => None,
        })
        .collect();
    assert!(
        medias
            .iter()
            .any(|(v, n)| (*v - 7.25).abs() < 1e-12 && *n == 4),
        "{medias:?}"
    );
    assert!(
        medias
            .iter()
            .any(|(v, n)| (*v - 6.2).abs() < 1e-12 && *n == 5),
        "{medias:?}"
    );
    if let Ok(dir) = std::env::var("VS_UI_CAPTURAS") {
        let m = h
            .state()
            .doc
            .pasos
            .iter()
            .find(|p| p.op.es_media())
            .unwrap()
            .id
            .clone();
        h.state_mut().seleccionar(Some(m));
        esperar(&mut h, |a| {
            a.sesion.vista.as_ref().is_some_and(|v| v.pagina.total == 4)
        });
        h.run_steps(4);
        if let Ok(img) = h.render() {
            img.save(format!("{dir}/21-motor-real-otros-datos.png"))
                .unwrap();
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// Aceptación del encargo con `ejemplos/aciertos.csv` y el motor real:
/// puntos = aciertos × 2, filtro puntos ≥ 4 → 9 de 12 filas (1 por valor,
/// 2 por ausencia); media 68/9 y mediana 8 tras el filtro; mediana 7 (n = 10)
/// sin él. Umbral 20 → error sin resultados viejos; deshacer lo restaura.
#[test]
fn aciertos_con_el_motor_real() {
    let mut h = abrir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/aciertos.csv"));
    let s = h.state().doc.fuente().unwrap().id.clone();
    let mediana = || Operacion::Resumir {
        columna: "puntos".into(),
        medida: Medida::Estadistico(c::Statistic::Median),
    };
    h.state_mut().editar(|d| {
        let calc = d.agregar(&s, Operacion::calcular("aciertos", 2.0, "puntos")).unwrap();
        let f = d.agregar(&calc, Operacion::filtrar("puntos", 4.0)).unwrap();
        d.agregar(&f, Operacion::media("puntos")).unwrap();
        d.agregar(&f, mediana()).unwrap();
        d.agregar(&calc, mediana()).unwrap();
    });
    let todos_vigentes = |a: &App| {
        a.doc
            .pasos
            .iter()
            .all(|p| matches!(a.estado(&p.id), EstadoPaso::Vigente(_)))
    };
    esperar(&mut h, todos_vigentes);
    let app = h.state();
    let mut medianas = vec![];
    let mut media_filtrada = None;
    for p in &app.doc.pasos {
        match app.estado(&p.id) {
            EstadoPaso::Vigente(c::Step::Filter {
                rows,
                excluded_false,
                excluded_missing,
                ..
            }) => assert_eq!((rows, excluded_false, excluded_missing), (9, 1, 2)),
            EstadoPaso::Vigente(c::Step::Mean { value, n, .. }) => media_filtrada = Some((value, n)),
            EstadoPaso::Vigente(c::Step::Summary {
                output: c::SummaryOutput::Scalar { value },
                n,
                ..
            }) => medianas.push((value, n)),
            _ => {}
        }
    }
    let (m, n) = media_filtrada.expect("media");
    assert_eq!(n, 9);
    assert!((m - 68.0 / 9.0).abs() < 1e-12, "{m}");
    assert!(medianas.contains(&(8.0, 9)) && medianas.contains(&(7.0, 10)), "{medianas:?}");
    let antes = h.state().doc.clone();

    // Umbral 20: error y ningún valor anterior a la vista.
    let f = h
        .state()
        .doc
        .pasos
        .iter()
        .find(|p| matches!(p.op, Operacion::Filtrar { .. }))
        .unwrap()
        .id
        .clone();
    h.state_mut().editar(|d| {
        if let Some(Operacion::Filtrar { condicion, .. }) = d.paso_mut(&f).map(|p| &mut p.op) {
            *condicion = Condicion::Comparar(c::Comparison::Ge, 20.0)
        }
    });
    esperar(&mut h, |a| {
        a.doc
            .pasos
            .iter()
            .filter(|p| matches!(a.estado(&p.id), EstadoPaso::Error(_)))
            .count()
            == 2
    });
    h.run_steps(3);
    assert!(h.query_by_label_contains("Vigente · 8 (n = 9)").is_none());
    assert!(h.query_by_label_contains("Vigente · 7,555556").is_none());
    assert!(h.query_by_label_contains("Vigente · 7 (n = 10)").is_some());

    // Deshacer restaura el umbral 4 y los resultados.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    esperar(&mut h, todos_vigentes);
    assert_eq!(h.state().doc, antes);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Vigente · 8 (n = 9)").is_some());
}
