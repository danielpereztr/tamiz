//! Pruebas de interfaz sin ventana (egui_kittest sobre el árbol AccessKit).
//! Recorren el análisis con ratón y solo con teclado, comprueban errores,
//! escalado y ventana pequeña, y guardan capturas con datos sintéticos.

use crate::app::{App, Opciones};
use crate::sesion::EstadoPaso;
use crate::simulado::{Control, Simulado};
use crate::tema;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;
use std::time::Duration;
use vs_contract as c;

const PREGUNTA: &str = "¿Cuál es la puntuación media si cada acierto vale dos puntos y excluimos los valores inferiores a 4 puntos?";

fn ruta_scores() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../contract/scores.csv").to_owned()
}

fn banco(tam: (f32, f32)) -> (Harness<'static, App>, Control) {
    let (motor, control) = Simulado::nuevo(Arc::new(|| {}));
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            pregunta: Some(PREGUNTA.into()),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let h = Harness::builder()
        .with_size(egui::vec2(tam.0, tam.1))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    (h, control)
}

/// Guarda una captura si hay GPU disponible (no falla sin ella).
fn captura(h: &mut Harness<'_, App>, nombre: &str) {
    let Ok(dir) = std::env::var("VS_UI_CAPTURAS") else {
        return;
    };
    match h.render() {
        Ok(img) => {
            let ruta = std::path::Path::new(&dir).join(format!("{nombre}.png"));
            img.save(&ruta).expect("guardar captura");
        }
        Err(e) => eprintln!("sin captura {nombre}: {e}"),
    }
}

fn pasos(h: &mut Harness<'_, App>, n: usize) {
    for _ in 0..n {
        h.step();
    }
}

fn esperar(h: &mut Harness<'_, App>, label: &str) {
    for _ in 0..180 {
        h.step();
        if h.query_by_label(label).is_some() {
            pasos(h, 4);
            return;
        }
        std::thread::sleep(Duration::from_millis(5))
    }
    panic!("No apareció {label}");
}

fn abrir_scores_con_raton(h: &mut Harness<'_, App>) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Ruta del archivo CSV")
        .click();
    h.run_steps(2);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Ruta del archivo CSV")
        .type_text(&ruta_scores());
    h.run_steps(2);
    h.get_by_label("Abrir").click();
    pasos(h, 6);
    assert!(
        h.query_by_label_contains("Revisa los datos").is_some(),
        "diálogo de revisión"
    );
    h.get_by_label("Usar estos datos").click();
    pasos(h, 6);
}

/// Clic en un elemento del lienzo. AccessKit expone sus rectángulos en
/// coordenadas de escena, así que se aplica la transformación del lienzo.
fn clic_lienzo(h: &mut Harness<'_, App>, etiqueta: &str) {
    let r = h.get_by_label_contains(etiqueta).rect();
    let t = h.state().transformacion_lienzo;
    let visible = (t * h.state().escena).shrink(12.0);
    if !visible.contains(t * r.center()) {
        // Como quien arrastra el lienzo: llevar el objetivo a la vista.
        let tam = h.state().escena.size();
        h.state_mut().escena = egui::Rect::from_center_size(r.center(), tam);
        pasos(h, 2);
    }
    let r = h.get_by_label_contains(etiqueta).rect();
    let p = h.state().transformacion_lienzo * r.center();
    h.event(egui::Event::PointerMoved(p));
    h.step();
    h.event(egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    h.event(egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
    h.step();
}

fn anadir(h: &mut Harness<'_, App>, desde: &str, operacion: &str) {
    clic_lienzo(h, &format!("Añadir paso después de «{desde}»"));
    pasos(h, 3);
    // Como una persona: se escribe el nombre para acotar la lista.
    h.event(egui::Event::Text(operacion.into()));
    pasos(h, 2);
    h.get_by_role_and_label(egui::accesskit::Role::Button, operacion)
        .click();
    pasos(h, 4);
}

fn escribir_numero(h: &mut Harness<'_, App>, etiqueta: &str, valor: &str) {
    editar_numero(h, etiqueta, valor);
    h.key_press(Key::Tab);
    pasos(h, 4);
}

fn editar_numero(h: &mut Harness<'_, App>, etiqueta: &str, valor: &str) {
    let campo = h.get_by_role_and_label(egui::accesskit::Role::TextInput, etiqueta);
    campo.click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, etiqueta)
        .type_text(valor);
    pasos(h, 4);
}

fn media_de(h: &Harness<'_, App>) -> Option<f64> {
    let app = h.state();
    let m = app.doc.pasos.iter().find(|p| p.op.es_media())?;
    match app.estado(&m.id) {
        EstadoPaso::Vigente(c::Step::Mean { value, .. }) => Some(value),
        _ => None,
    }
}

/// Recorrido 1–4 de docs/producto.md con ratón.
fn construir_con_raton(h: &mut Harness<'_, App>) {
    abrir_scores_con_raton(h);
    captura(h, "01-datos-abiertos");
    anadir(h, "Tabla de datos", "Calcular columna");
    // Nombre «puntos» y factor 2.
    let nombre = h.get_by_role_and_label(
        egui::accesskit::Role::TextInput,
        "Nombre de la columna nueva",
    );
    nombre.click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_role_and_label(
        egui::accesskit::Role::TextInput,
        "Nombre de la columna nueva",
    )
    .type_text("puntos");
    pasos(h, 3);
    escribir_numero(h, "Factor", "2");
    captura(h, "02-calcular-puntos");
    anadir(h, "Calcular «puntos»", "Filtrar filas");
    escribir_numero(h, "Umbral", "4");
    captura(h, "03-filtrar");
    anadir(h, "Filtrar filas", "Media");
    pasos(h, 6);
}

#[test]
fn recorrido_con_raton() {
    let (mut h, _) = banco((1440.0, 900.0));
    construir_con_raton(&mut h);
    assert_eq!(media_de(&h), Some(6.0));
    // Parámetros: cifra, n y alcance.
    assert!(h.query_by_label_contains("n = 3 valores válidos").is_some());
    assert!(
        h.query_by_label_contains("No es una estimación de todo el grupo")
            .is_some()
    );
    captura(&mut h, "04-media");
    // Explicación: sustitución con los valores del motor.
    h.get_by_label("Ver cómo se calcula").click();
    pasos(&mut h, 3);
    assert!(
        h.query_by_label_contains("(4 + 6 + 8) / 3 = 18 / 3 = 6")
            .is_some(),
        "explicación de la media"
    );
    assert!(h.query_by_label_contains("CON TUS DATOS").is_some());
    h.get_by_label("Parámetros").click();
    pasos(&mut h, 3);

    // Seleccionar el filtro muestra 3 de 5 filas con descartes separados.
    clic_lienzo(&mut h, "Filtrar filas. puntos ≥ 4");
    pasos(&mut h, 6);
    assert!(h.query_by_label_contains("3 de 5 filas cumplen").is_some());
    assert!(
        h.query_by_label_contains("1 descartadas por no tener dato")
            .is_some()
    );
    // Seleccionar el cálculo explica por fila.
    clic_lienzo(&mut h, "Calcular «puntos». puntos = aciertos");
    pasos(&mut h, 6);
    assert!(
        h.query_by_label("3 × 2 = 6").is_some(),
        "explicación por fila"
    );
    captura(&mut h, "05-explicacion-fila");
}

#[test]
fn umbral_diez_muestra_error_y_nunca_el_valor_anterior() {
    let (mut h, _) = banco((1440.0, 900.0));
    construir_con_raton(&mut h);
    clic_lienzo(&mut h, "Filtrar filas. puntos ≥ 4");
    pasos(&mut h, 4);
    escribir_numero(&mut h, "Umbral", "10");
    // Volver a la media.
    clic_lienzo(&mut h, "Media. media de puntos");
    pasos(&mut h, 6);
    assert_eq!(media_de(&h), None);
    assert!(
        h.query_by_label_contains("Ninguna fila cumple el filtro")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("código NO_VALID_VALUES")
            .is_some()
    );
    assert!(
        h.query_by_label("6").is_none(),
        "el 6 anterior no se presenta"
    );
    captura(&mut h, "06-umbral-10");
    // La acción lleva al filtro.
    h.get_by_label("Editar «Filtrar filas»").click();
    pasos(&mut h, 4);
    assert_eq!(
        h.state()
            .sel
            .as_deref()
            .and_then(|s| h.state().doc.paso(s))
            .map(|p| p.op.tipo()),
        Some(crate::documento::TipoPaso::Filtrar)
    );
    // Deshacer recupera 4 → 6.
    h.key_press(Key::Escape);
    pasos(&mut h, 2);
    h.state_mut().deshacer();
    pasos(&mut h, 6);
    let app = h.state();
    let estados: Vec<_> = app
        .doc
        .pasos
        .iter()
        .map(|p| (p.op.clone(), app.estado(&p.id)))
        .collect();
    assert_eq!(media_de(&h), Some(6.0), "{estados:#?}");
}

#[test]
fn rama_sin_filtro_y_umbral_seis() {
    let (mut h, _) = banco((1440.0, 900.0));
    construir_con_raton(&mut h);
    anadir(&mut h, "Calcular «puntos»", "Media");
    pasos(&mut h, 6);
    let app = h.state();
    let medias: Vec<_> = app
        .doc
        .pasos
        .iter()
        .filter(|p| p.op.es_media())
        .map(|p| app.estado(&p.id))
        .collect();
    assert!(medias.iter().any(
        |e| matches!(e, EstadoPaso::Vigente(c::Step::Mean { value, n: 4, .. }) if *value == 5.0)
    ));
    clic_lienzo(&mut h, "Filtrar filas. puntos ≥ 4");
    pasos(&mut h, 4);
    escribir_numero(&mut h, "Umbral", "6");
    let app = h.state();
    let valores: Vec<f64> = app
        .doc
        .pasos
        .iter()
        .filter_map(|p| match app.estado(&p.id) {
            EstadoPaso::Vigente(c::Step::Mean { value, .. }) => Some(value),
            _ => None,
        })
        .collect();
    assert!(
        valores.contains(&7.0) && valores.contains(&5.0),
        "{valores:?}"
    );
    clic_lienzo(&mut h, "Vigente · 7 (n = 2)");
    pasos(&mut h, 4);
    captura(&mut h, "07-rama-comparacion");
}

#[test]
fn recorrido_solo_con_teclado() {
    let (mut h, _) = banco((1440.0, 900.0));
    // Ctrl+O lleva el foco a la ruta (sin selector nativo).
    h.key_press_modifiers(Modifiers::COMMAND, Key::O);
    pasos(&mut h, 3);
    h.event(egui::Event::Text(ruta_scores()));
    pasos(&mut h, 2);
    h.key_press(Key::Enter);
    pasos(&mut h, 6);
    // El botón «Usar estos datos» recibe el foco: Intro confirma.
    h.key_press(Key::Enter);
    pasos(&mut h, 6);
    assert!(
        h.state().doc.dataset.is_some(),
        "datos confirmados con teclado"
    );
    // Con la tabla seleccionada, A abre la paleta; se busca por sinónimo.
    h.key_press(Key::A);
    pasos(&mut h, 3);
    h.event(egui::Event::Text("multipl".into()));
    pasos(&mut h, 2);
    h.key_press(Key::Enter);
    pasos(&mut h, 4);
    // El foco queda en el primer control del inspector: Tab hasta el nombre.
    let doc = &h.state().doc;
    assert_eq!(doc.pasos.len(), 2);
    teclear_en(&mut h, "Nombre de la columna nueva", "puntos");
    teclear_en(&mut h, "Factor", "2");
    h.key_press(Key::Escape);
    pasos(&mut h, 2);
    soltar_foco(&mut h);
    h.key_press(Key::A);
    pasos(&mut h, 3);
    h.event(egui::Event::Text("excluir".into()));
    pasos(&mut h, 2);
    h.key_press(Key::Enter);
    pasos(&mut h, 4);
    teclear_en(&mut h, "Umbral", "4");
    soltar_foco(&mut h);
    h.key_press(Key::A);
    pasos(&mut h, 3);
    h.event(egui::Event::Text("promedio".into()));
    pasos(&mut h, 2);
    h.key_press(Key::Enter);
    pasos(&mut h, 8);
    assert_eq!(media_de(&h), Some(6.0));
    // Flechas: izquierda va a la entrada (el filtro).
    soltar_foco(&mut h);
    h.key_press(Key::ArrowLeft);
    pasos(&mut h, 3);
    let sel = h.state().sel.clone().unwrap();
    assert!(matches!(
        h.state().doc.paso(&sel).unwrap().op,
        crate::documento::Operacion::Filtrar { .. }
    ));
    // Ctrl+Z deshace y Ctrl+Mayús+Z rehace sin perder el resultado.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    pasos(&mut h, 6);
    assert_eq!(media_de(&h), None, "deshacer quita la media");
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    pasos(&mut h, 6);
    assert_eq!(media_de(&h), Some(6.0));
    // L cambia a la lista accesible con el mismo análisis.
    h.key_press(Key::L);
    pasos(&mut h, 3);
    assert!(h.query_by_label_contains("4. Media").is_some());
    captura(&mut h, "08-lista-teclado");
}

/// Recorre con Tab hasta el control `etiqueta` y escribe `valor`.
fn teclear_en(h: &mut Harness<'_, App>, etiqueta: &str, valor: &str) {
    for _ in 0..40 {
        if h.query_by_role_and_label(egui::accesskit::Role::TextInput, etiqueta)
            .is_some_and(|n| n.is_focused())
        {
            h.key_press_modifiers(Modifiers::COMMAND, Key::A);
            h.event(egui::Event::Text(valor.into()));
            pasos(h, 4);
            return;
        }
        h.key_press(Key::Tab);
        pasos(h, 1);
    }
    panic!("no se alcanzó «{etiqueta}» con Tab");
}

/// Quita el foco de los campos para que las teclas de lienzo actúen.
fn soltar_foco(h: &mut Harness<'_, App>) {
    h.key_press(Key::Escape);
    pasos(h, 2);
    let ctx = h.ctx.clone();
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    pasos(h, 2);
}

#[test]
fn respuesta_tardia_en_pantalla_termina_en_siete() {
    let (mut h, control) = banco((1440.0, 900.0));
    construir_con_raton(&mut h);
    control.manual(true);
    control.cancelacion_tardia(true);
    clic_lienzo(&mut h, "Filtrar filas. puntos ≥ 4");
    pasos(&mut h, 4);
    escribir_numero(&mut h, "Umbral", "6");
    control.entregar_invertido();
    pasos(&mut h, 6);
    assert_eq!(media_de(&h), Some(7.0));
    assert!(h.state().sesion.descartados > 0);
}

/// 1920×1080 al 200 %: 960×540 puntos lógicos, el caso habitual con zoom.
#[test]
fn escalado_200_en_pantalla_completa() {
    let (mut h, _) = banco((1920.0, 1080.0));
    h.set_pixels_per_point(2.0);
    pasos(&mut h, 2);
    construir_con_raton(&mut h);
    assert_eq!(media_de(&h), Some(6.0));
    // El panel lateral se pliega y se recupera con su botón; dentro,
    // «Datos» y «Operaciones» se alternan.
    assert!(h.query_by_label("Ruta del archivo CSV").is_none());
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Panel lateral")
        .click();
    pasos(&mut h, 3);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Datos")
        .click();
    pasos(&mut h, 3);
    assert!(
        h.query_by_role_and_label(egui::accesskit::Role::TextInput, "Ruta del archivo CSV")
            .is_some()
    );
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Panel lateral")
        .click();
    pasos(&mut h, 3);
    captura(&mut h, "09-escala-200-pantalla-completa");
}

#[test]
fn escalado_200_y_ventana_pequena() {
    let (mut h, _) = banco((960.0, 600.0));
    construir_con_raton(&mut h);
    h.set_pixels_per_point(2.0);
    pasos(&mut h, 6);
    assert_eq!(media_de(&h), Some(6.0));
    // 480×300 puntos: vistas en pestañas.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Inspector")
        .click();
    pasos(&mut h, 4);
    assert!(h.query_by_label_contains("n = 3 valores válidos").is_some());
    captura(&mut h, "09b-escala-200-ventana-pequena");
}

#[test]
fn motor_desconectado_se_comunica_sin_bloquear() {
    let (mut h, control) = banco((1440.0, 900.0));
    construir_con_raton(&mut h);
    control.desconectar();
    pasos(&mut h, 4);
    assert!(h.query_by_label_contains("El motor no responde").is_some());
    // La edición sigue funcionando.
    clic_lienzo(&mut h, "Filtrar filas. puntos ≥ 4");
    pasos(&mut h, 4);
    escribir_numero(&mut h, "Umbral", "6");
    assert_eq!(media_de(&h), None);
    captura(&mut h, "10-motor-desconectado");
}

#[test]
fn csv_invalido_indica_fila_y_columna() {
    let (mut h, _) = banco((1440.0, 900.0));
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Ruta del archivo CSV")
        .click();
    h.run_steps(2);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Ruta del archivo CSV")
        .type_text("/datos/roto.csv");
    h.run_steps(2);
    h.get_by_label("Abrir").click();
    pasos(&mut h, 6);
    assert!(
        h.query_by_label_contains("El archivo CSV no es válido")
            .is_some()
    );
    assert!(h.query_by_label_contains("fila 4").is_some());
    assert!(h.query_by_label_contains("código INVALID_CSV").is_some());
    captura(&mut h, "11-csv-invalido");
}

#[test]
fn borrar_con_dependientes_pide_confirmacion() {
    let (mut h, _) = banco((1440.0, 900.0));
    construir_con_raton(&mut h);
    clic_lienzo(&mut h, "Calcular «puntos». puntos = aciertos");
    pasos(&mut h, 3);
    h.get_by_label("Borrar paso (Supr)").click();
    pasos(&mut h, 3);
    assert!(
        h.query_by_label_contains("2 paso(s) dependen de este")
            .is_some()
    );
    captura(&mut h, "12-borrar-impacto");
    h.get_by_label("Cancelar").click();
    pasos(&mut h, 3);
    assert_eq!(h.state().doc.pasos.len(), 4);
}

// ── Rediseño: biblioteca, ficha y aceptación con ejemplos/aciertos.csv ───

fn ruta_aciertos() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/aciertos.csv").to_owned()
}

/// Huella del análisis: abrir o cerrar ayuda no debe cambiarla.
fn huella(h: &Harness<'_, App>) -> (crate::documento::Documento, bool, bool, u64) {
    let app = h.state();
    (
        app.doc.clone(),
        app.hist.puede_deshacer(),
        app.hist.puede_rehacer(),
        app.sesion.revision(),
    )
}

fn paso_de(h: &Harness<'_, App>, id_catalogo: &str, n: usize) -> Option<String> {
    h.state()
        .doc
        .pasos
        .iter()
        .filter(|p| p.op.id_catalogo() == id_catalogo)
        .nth(n)
        .map(|p| p.id.clone())
}

fn step_de(h: &Harness<'_, App>, id: &str) -> Option<c::Step> {
    match h.state().estado(id) {
        EstadoPaso::Vigente(s) => Some(s),
        _ => None,
    }
}

fn mediana(h: &Harness<'_, App>, n: usize) -> Option<(f64, u64)> {
    let id = paso_de(h, "median", n)?;
    match step_de(h, &id)? {
        c::Step::Summary {
            output: c::SummaryOutput::Scalar { value },
            n,
            ..
        } => Some((value, n)),
        _ => None,
    }
}

fn abrir_con_raton(h: &mut Harness<'_, App>, ruta: &str) {
    if h.query_by_role_and_label(egui::accesskit::Role::TextInput, "Ruta del archivo CSV")
        .is_none()
    {
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Datos")
            .click();
        pasos(h, 3);
    }
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Ruta del archivo CSV")
        .click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Ruta del archivo CSV")
        .type_text(ruta);
    h.run_steps(2);
    h.get_by_label("Abrir").click();
    pasos(h, 6);
    h.get_by_label("Usar estos datos").click();
    pasos(h, 6);
}

/// Elige `opcion` en el desplegable `selector` con el ratón.
fn elegir(h: &mut Harness<'_, App>, selector: &str, opcion: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, selector)
        .click();
    pasos(h, 3);
    h.get_by_role_and_label(egui::accesskit::Role::Button, opcion)
        .click();
    pasos(h, 4);
}

/// Recorrido de aceptación con ratón: puntos = aciertos × 2, puntos ≥ 4,
/// mediana y media tras el filtro y mediana sin filtro.
fn construir_aciertos(h: &mut Harness<'_, App>) {
    abrir_con_raton(h, &ruta_aciertos());
    assert_eq!(h.state().doc.dataset.as_ref().map(|d| d.filas), Some(12));
    anadir(h, "Tabla de datos", "Calcular columna");
    elegir(h, "Columna horas_estudio", "aciertos");
    let nombre = h.get_by_role_and_label(
        egui::accesskit::Role::TextInput,
        "Nombre de la columna nueva",
    );
    nombre.click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_role_and_label(
        egui::accesskit::Role::TextInput,
        "Nombre de la columna nueva",
    )
    .type_text("puntos");
    pasos(h, 3);
    escribir_numero(h, "Factor", "2");
    anadir(h, "Calcular «puntos»", "Filtrar filas");
    escribir_numero(h, "Umbral", "4");
    anadir(h, "Filtrar filas", "Mediana");
    anadir(h, "Filtrar filas", "Media");
    anadir(h, "Calcular «puntos»", "Mediana");
    pasos(h, 6);
}

#[test]
fn aceptacion_aciertos_con_raton() {
    let (mut h, _) = banco((1440.0, 900.0));
    construir_aciertos(&mut h);

    // 9 de 12 filas: 1 excluida por valor y 2 por ausencia.
    let filtro = paso_de(&h, "filter", 0).expect("filtro");
    assert!(matches!(
        step_de(&h, &filtro),
        Some(c::Step::Filter {
            rows: 9,
            excluded_false: 1,
            excluded_missing: 2,
            ..
        })
    ));
    // Mediana 8 y media 68/9 tras el filtro; mediana 7 con n = 10 antes.
    assert_eq!(mediana(&h, 0), Some((8.0, 9)));
    assert_eq!(mediana(&h, 1), Some((7.0, 10)));
    let media = paso_de(&h, "mean", 0).unwrap();
    assert!(matches!(
        step_de(&h, &media),
        Some(c::Step::Mean { value, n: 9, .. }) if (value - 68.0 / 9.0).abs() < 1e-12
    ));
    // Las tarjetas de resultado muestran la cifra, n y la rama.
    assert!(
        h.query_by_label_contains("Mediana. mediana de puntos. Vigente · 8 (n = 9)")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("Vigente · 7,555556 (n = 9)")
            .is_some()
    );
    assert!(h.query_by_label_contains("Vigente · 7 (n = 10)").is_some());

    // El filtro explica sus descartes con texto.
    clic_lienzo(&mut h, "Filtrar filas. puntos ≥ 4");
    pasos(&mut h, 4);
    assert!(h.query_by_label_contains("9 de 12 filas cumplen").is_some());
    assert!(
        h.query_by_label_contains("1 descartadas por puntos < 4")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("2 descartadas por no tener dato")
            .is_some()
    );

    // La explicación de la mediana sin filtro sustituye con los puntos del motor.
    clic_lienzo(&mut h, "Vigente · 7 (n = 10)");
    pasos(&mut h, 3);
    h.get_by_label("Ver cómo se calcula").click();
    pasos(&mut h, 3);
    assert!(h.query_by_label_contains("6 + 0,5 × (8 − 6) = 7").is_some());
    assert!(
        h.query_by_label_contains("entre posiciones 5 y 6")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("10 valores válidos de puntos")
            .is_some()
    );

    // Abrir y cerrar la ficha conserva grafo, historial y revisión.
    let antes = huella(&h);
    h.get_by_label("¿Qué hace «Mediana»?").click();
    pasos(&mut h, 3);
    assert!(h.query_by_label_contains("EJEMPLO").is_some());
    h.get_by_label("Siguiente").click();
    pasos(&mut h, 2);
    h.key_press(Key::Escape);
    pasos(&mut h, 3);
    assert!(h.state().ficha.is_none());
    assert_eq!(huella(&h), antes, "la ayuda no modifica el análisis");

    // Umbral 20: ningún resultado viejo a la vista; deshacer lo recupera.
    clic_lienzo(&mut h, "Filtrar filas. puntos ≥ 4");
    pasos(&mut h, 3);
    h.get_by_label("Parámetros").click();
    pasos(&mut h, 2);
    escribir_numero(&mut h, "Umbral", "20");
    pasos(&mut h, 6);
    let estado_mediana = h.state().estado(&paso_de(&h, "median", 0).unwrap());
    assert!(
        matches!(estado_mediana, EstadoPaso::Error(_)),
        "{estado_mediana:?}"
    );
    assert!(h.query_by_label_contains("Vigente · 8").is_none());
    assert!(h.query_by_label_contains("7,555556").is_none());
    assert!(
        h.query_all_by_label_contains("0 de 12 filas")
            .next()
            .is_some()
    );
    // La rama sin filtro no se ve afectada.
    assert_eq!(mediana(&h, 1), Some((7.0, 10)));
    h.key_press(Key::Escape);
    pasos(&mut h, 2);
    soltar_foco(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    pasos(&mut h, 6);
    assert_eq!(mediana(&h, 0), Some((8.0, 9)));
}

#[test]
fn aceptacion_aciertos_con_teclado() {
    let (mut h, _) = banco((1440.0, 900.0));
    h.key_press_modifiers(Modifiers::COMMAND, Key::O);
    pasos(&mut h, 3);
    h.event(egui::Event::Text(ruta_aciertos()));
    pasos(&mut h, 2);
    h.key_press(Key::Enter);
    pasos(&mut h, 6);
    h.key_press(Key::Enter);
    pasos(&mut h, 6);
    assert!(h.state().doc.dataset.is_some());
    // Calcular: la columna se elige con ↑/↓ como en un selector nativo.
    h.key_press(Key::A);
    pasos(&mut h, 3);
    h.event(egui::Event::Text("multipl".into()));
    pasos(&mut h, 2);
    h.key_press(Key::Enter);
    pasos(&mut h, 4);
    teclear_en(&mut h, "Nombre de la columna nueva", "puntos");
    for _ in 0..20 {
        if h.query_by_role_and_label(egui::accesskit::Role::ComboBox, "Columna horas_estudio")
            .is_some_and(|n| n.is_focused())
        {
            break;
        }
        h.key_press(Key::Tab);
        pasos(&mut h, 1);
    }
    h.key_press(Key::ArrowDown);
    pasos(&mut h, 3);
    assert!(
        h.query_by_role_and_label(egui::accesskit::Role::ComboBox, "Columna aciertos")
            .is_some()
    );
    teclear_en(&mut h, "Factor", "2");
    soltar_foco(&mut h);
    h.key_press(Key::A);
    pasos(&mut h, 3);
    h.event(egui::Event::Text("excluir".into()));
    pasos(&mut h, 2);
    h.key_press(Key::Enter);
    pasos(&mut h, 4);
    teclear_en(&mut h, "Umbral", "4");
    soltar_foco(&mut h);
    // La mediana se encuentra por la pregunta que responde.
    h.key_press(Key::A);
    pasos(&mut h, 3);
    h.event(egui::Event::Text("valor central".into()));
    pasos(&mut h, 2);
    // F1 explica antes de añadir; Esc vuelve a la paleta sin añadir nada.
    h.key_press(Key::F1);
    pasos(&mut h, 3);
    assert_eq!(h.state().ficha.as_ref().map(|f| f.id), Some("median"));
    assert_eq!(h.state().doc.pasos.len(), 3, "consultar no añade pasos");
    h.key_press(Key::Escape);
    pasos(&mut h, 3);
    assert!(h.state().ficha.is_none());
    assert!(h.state().paleta.is_some(), "la paleta sigue abierta");
    h.key_press(Key::Enter);
    pasos(&mut h, 8);
    assert_eq!(mediana(&h, 0), Some((8.0, 9)));
}

#[test]
fn buscar_promedio_y_consultar_no_crea_pasos() {
    let (mut h, _) = banco((1440.0, 900.0));
    // Antes de importar ya se puede buscar en la biblioteca.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Operaciones")
        .click();
    pasos(&mut h, 3);
    h.get_by_role_and_label(egui::accesskit::Role::SearchInput, "Buscar operación")
        .click();
    pasos(&mut h, 2);
    h.get_by_role_and_label(egui::accesskit::Role::SearchInput, "Buscar operación")
        .type_text("promedio");
    pasos(&mut h, 3);
    assert!(h.query_by_label("¿Qué hace «Media»?").is_some());
    assert!(h.query_by_label("¿Qué hace «Mediana»?").is_none());
    // Sin datos, «Añadir» no está disponible y se dice por qué.
    assert!(
        h.query_all_by_label_contains("Falta abrir una tabla de datos")
            .next()
            .is_some()
    );
    let antes = huella(&h);
    // Tab hasta «¿Qué hace?»; F1 abre la ficha y Esc devuelve el foco.
    for _ in 0..10 {
        if h.query_by_label("¿Qué hace «Media»?")
            .is_some_and(|n| n.is_focused())
        {
            break;
        }
        h.key_press(Key::Tab);
        pasos(&mut h, 1);
    }
    assert!(h.get_by_label("¿Qué hace «Media»?").is_focused());
    h.key_press(Key::F1);
    pasos(&mut h, 3);
    assert_eq!(h.state().ficha.as_ref().map(|f| f.id), Some("mean"));
    assert!(h.query_by_label_contains("datos inventados").is_some());
    captura(&mut h, "ayuda-sin-datos");
    h.key_press(Key::Escape);
    pasos(&mut h, 3);
    assert!(h.state().ficha.is_none());
    assert!(
        h.get_by_label("¿Qué hace «Media»?").is_focused(),
        "el foco vuelve al botón que abrió la ficha"
    );
    // Con el ratón: abrir, fijar y cerrar.
    h.get_by_label("¿Qué hace «Media»?").click();
    pasos(&mut h, 3);
    h.get_by_label("Fijar").click();
    pasos(&mut h, 2);
    assert!(h.state().ficha.as_ref().is_some_and(|f| f.fijada));
    h.get_by_label("Cerrar la explicación (Esc)").click();
    pasos(&mut h, 2);
    assert!(h.state().ficha.is_none());
    assert!(h.state().doc.pasos.is_empty());
    assert_eq!(huella(&h), antes);
}

#[test]
fn otra_tabla_con_mediana_y_rama() {
    // Mismo recorrido con scores.csv: la mediana pasa por el adaptador del
    // contrato nuevo y la media sigue con la forma v1.
    let (mut h, _) = banco((1440.0, 900.0));
    construir_con_raton(&mut h);
    let nodos = h
        .state()
        .doc
        .subgrafo(&paso_de(&h, "mean", 0).unwrap())
        .unwrap();
    let json = serde_json::to_value(&nodos).unwrap();
    let ops: Vec<&str> = json
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["op"].as_str())
        .collect();
    assert!(ops.contains(&"derive") && ops.contains(&"mean"), "{ops:?}");
    assert!(h.query_by_label_contains("si puntos ≥ 4").is_some());
}

/// Matriz de capturas del rediseño: primer uso, biblioteca, ayuda,
/// comparación y error, en ventanas de 1440×900 y 960×600 píxeles, al 100 % y
/// al 200 % (a 200 % la superficie útil es la mitad: 720×450 y 480×300
/// puntos). Cada configuración usa su propia ventana y en cada escena se
/// comprueba además que lo esencial sigue accesible.
#[test]
fn matriz_de_capturas() {
    use crate::app::{ModoLienzo, VistaEstrecha};
    if let Ok(dir) = std::env::var("VS_UI_CAPTURAS") {
        std::fs::create_dir_all(std::path::Path::new(&dir).join("redisenio")).unwrap();
    }
    for (nombre, tam, ppp) in [
        ("1440x900-100", (1440.0, 900.0), 1.0),
        ("1440x900-200", (1440.0, 900.0), 2.0),
        ("960x600-100", (960.0, 600.0), 1.0),
        ("960x600-200", (960.0, 600.0), 2.0),
    ] {
        let (mut h, _) = banco(tam);
        h.set_pixels_per_point(ppp);
        pasos(&mut h, 3);
        // El flujo se construye a escala 1 (con ratón sobre el lienzo) y se
        // vuelve a la escala de la configuración para cada captura.
        let mostrar = |h: &mut Harness<'_, App>, escena: &str, vista: VistaEstrecha| {
            h.state_mut().vista_estrecha = vista;
            h.state_mut().encuadrar = true;
            pasos(h, 4);
            captura(h, &format!("redisenio/{escena}-{nombre}"));
        };

        // 1. Primer uso con el selector de escritorio.
        h.state_mut().selector = Some(Box::new(|| Some(ruta_scores().into())));
        mostrar(&mut h, "1-primer-uso", VistaEstrecha::Lienzo);
        assert!(
            h.query_all_by_label_contains("Abrir Excel, CSV o proyecto")
                .next()
                .is_some(),
            "{nombre}: acción de abrir"
        );

        let abrir =
            h.get_by_role_and_label(egui::accesskit::Role::Button, "Abrir Excel, CSV o proyecto");
        abrir.click();
        pasos(&mut h, 6);
        assert!(h.query_by_label_contains("Revisa los datos").is_some());
        h.key_press(Key::Escape);
        pasos(&mut h, 4);
        assert!(h.state().doc.dataset.is_none());
        h.state_mut().selector = None;
        // 2. Biblioteca: paleta desde el filtro, buscando por la pregunta.
        h.set_pixels_per_point(1.0);
        pasos(&mut h, 3);
        construir_aciertos(&mut h);
        h.set_pixels_per_point(ppp);
        let filtro = paso_de(&h, "filter", 0).unwrap();
        h.state_mut().seleccionar(Some(filtro.clone()));
        h.state_mut().paleta = Some(crate::biblioteca::Paleta {
            filtro: "centro".into(),
            ..crate::biblioteca::Paleta::nueva(crate::app::Destino::Despues(filtro), None)
        });
        mostrar(&mut h, "2-biblioteca", VistaEstrecha::Lienzo);
        assert!(
            h.query_by_role_and_label(egui::accesskit::Role::Button, "Mediana")
                .is_some(),
            "{nombre}: la búsqueda por la pregunta encuentra la mediana"
        );
        h.state_mut().paleta = None;

        // 3. Ayuda con tus datos: mediana sin filtro (interpola entre 6 y 8).
        let mediana_rama = paso_de(&h, "median", 1).unwrap();
        h.state_mut().seleccionar(Some(mediana_rama));
        h.state_mut().abrir_ficha("median", None);
        mostrar(&mut h, "3-ayuda", VistaEstrecha::Inspector);
        assert!(
            h.query_by_label_contains("6 + 0,5 × (8 − 6) = 7").is_some(),
            "{nombre}: sustitución del motor"
        );
        let ctx = h.ctx.clone();
        h.state_mut().cerrar_ficha(&ctx);

        // 4. Comparación: mediana tras el filtro frente a la rama sin filtro.
        let mediana = paso_de(&h, "median", 0).unwrap();
        h.state_mut().seleccionar(Some(mediana));
        mostrar(&mut h, "4-comparacion", VistaEstrecha::Lienzo);
        if h.state().modo == ModoLienzo::Lienzo {
            assert!(
                h.query_by_label_contains("Vigente · 8 (n = 9). si puntos ≥ 4")
                    .is_some(),
                "{nombre}: resultado con su rama"
            );
        }

        // 5. Error: umbral 20, sin resultados viejos.
        let filtro = paso_de(&h, "filter", 0).unwrap();
        h.state_mut().editar(|d| {
            if let Some(crate::documento::Operacion::Filtrar { condicion, .. }) =
                d.paso_mut(&filtro).map(|p| &mut p.op)
            {
                *condicion = crate::documento::Condicion::Comparar(c::Comparison::Ge, 20.0);
            }
        });
        pasos(&mut h, 6);
        let mediana = paso_de(&h, "median", 0).unwrap();
        h.state_mut().seleccionar(Some(mediana));
        mostrar(&mut h, "5-error", VistaEstrecha::Inspector);
        assert!(
            h.query_by_label_contains("Ninguna fila cumple el filtro")
                .is_some(),
            "{nombre}: error con acción"
        );
        assert!(h.query_by_label_contains("Vigente · 8").is_none());
    }
}

#[test]
fn modelos_desde_calcular() {
    let (mut h, _) = banco((1440.0, 900.0));
    abrir_scores_con_raton(&mut h);
    anadir(&mut h, "Tabla de datos", "Calcular columna");
    assert!(h.query_by_label("Transformar o predecir").is_none());
    let id = h.state().sel.clone().unwrap();
    h.state_mut()
        .crear_paso(&crate::app::Destino::Despues(id), "linear");
    pasos(&mut h, 6);
    assert!(
        h.state()
            .doc
            .paso(h.state().sel.as_ref().unwrap())
            .unwrap()
            .pendiente()
    );
    captura(&mut h, "modelo-configuracion");
}

#[test]
fn prediccion_con_motor_real() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/prediccion.csv");
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            abrir_al_inicio: Some(path.into()),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 1100.0))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 12);
    h.get_by_label("Usar estos datos").click();
    pasos(&mut h, 8);
    h.get_by_label("Ir a la página").click();
    pasos(&mut h, 3);
    h.event(egui::Event::Text("2".into()));
    h.key_press(Key::Enter);
    pasos(&mut h, 5);
    assert_eq!(h.state().pagina, 1);
    h.get_by_label("Anterior").click();
    pasos(&mut h, 5);
    assert_eq!(h.state().pagina, 0);
    let crear = |h: &mut Harness<'_, App>, op| {
        let app = h.state_mut();
        let mut id = String::new();
        app.editar(|d| {
            let fuente = d.fuente().unwrap().id.clone();
            id = d.modelo_vacio(op);
            let paso = d.paso_mut(&id).unwrap();
            paso.entrada = Some(fuente);
            if let crate::documento::Operacion::Calcular {
                columna,
                operando: crate::documento::Operando::Modelo { objetivo, .. },
                ..
            } = &mut paso.op
            {
                *columna = "horas".into();
                *objetivo = "aprobado".into();
            }
        });
        app.seleccionar(Some(id));
        pasos(h, 10);
    };
    crear(&mut h, c::Arithmetic::Logistic { threshold: 50 });
    h.get_by_label_contains("Otras entradas").click();
    pasos(&mut h, 8);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "practicas")
        .click();
    pasos(&mut h, 10);
    let app = h.state();
    let id = app.sel.as_deref().unwrap();
    let EstadoPaso::Vigente(c::Step::Model { report, .. }) = app.estado(id) else {
        panic!("{:?}", app.estado(id))
    };
    assert_eq!(report.confusion, Some([[16, 3], [1, 12]]));
    captura(&mut h, "clasificacion-real");
    crear(
        &mut h,
        c::Arithmetic::Neural {
            hidden: 6,
            epochs: 150,
        },
    );
    h.get_by_label_contains("Otras entradas").click();
    pasos(&mut h, 6);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "practicas")
        .click();
    pasos(&mut h, 8);
    h.get_by_label("Segunda capa oculta").click();
    pasos(&mut h, 5);
    h.get_by_label("Editar X e Y").click();
    pasos(&mut h, 8);
    elegir(&mut h, "Columna aprobado", "curva");
    h.get_by_label("Editar X e Y").click();
    pasos(&mut h, 6);
    h.get_by_label_contains("Otras entradas").click();
    h.state_mut().encuadrar = true;
    pasos(&mut h, 8);
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    loop {
        h.step();
        let app = h.state();
        if let EstadoPaso::Vigente(c::Step::Model { report, .. }) =
            app.estado(app.sel.as_deref().unwrap())
        {
            assert!(report.multiple && report.rmse < report.baseline_rmse);
            break;
        }
        assert!(std::time::Instant::now() < deadline);
    }
    pasos(&mut h, 4);
    h.get_by_label("Pesos y sesgos");
    h.get_by_label("Oculta 2").click();
    pasos(&mut h, 6);
    captura(&mut h, "red-real");
    h.get_by_label("X · horas  ×").click();
    pasos(&mut h, 6);
    h.get_by_label("X · practicas  ×");
}

#[test]
fn ejemplo_y_busqueda_de_columnas() {
    let (mut h, _) = banco((1440.0, 900.0));
    h.get_by_label("Notas y valores ausentes").click();
    pasos(&mut h, 8);
    h.get_by_label("Usar estos datos").click();
    pasos(&mut h, 6);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    pasos(&mut h, 3);
    h.event(egui::Event::Text("aciertos".into()));
    pasos(&mut h, 3);
    assert_eq!(h.state().buscar_columna, "aciertos");
    h.get_by_label("Limpiar").click();
    pasos(&mut h, 3);
    h.get_by_label("Más ausentes primero").click();
    pasos(&mut h, 3);
    assert!(h.state().ordenar_ausentes);
    h.get_by_label_contains("Con ausentes (").click();
    pasos(&mut h, 3);
    assert!(h.state().solo_ausentes);
    h.get_by_label("Buscar columna").click();
    pasos(&mut h, 2);
    h.get_by_label("Buscar columna").type_text("INEXISTENTE");
    pasos(&mut h, 3);
    assert!(h.query_by_label("Ninguna columna coincide.").is_some());
    h.get_by_label("Limpiar").click();
    pasos(&mut h, 3);
    assert!(h.state().buscar_columna.is_empty());
    assert!(!h.state().solo_ausentes);
    assert!(!h.state().ordenar_ausentes);
}

#[test]
fn comparar_ramas_sin_modificar_el_documento() {
    let (mut h, _) = banco((1440.0, 900.0));
    construir_aciertos(&mut h);
    let antes = huella(&h);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::R);
    pasos(&mut h, 5);
    assert!(h.state().comparar);
    assert!(h.query_by_label("Comparación de resultados").is_some());
    assert!(h.query_all_by_label("7,555556").next().is_some());
    captura(&mut h, "comparador");
    h.key_press(Key::Escape);
    pasos(&mut h, 4);
    assert!(!h.state().comparar);
    assert_eq!(antes, huella(&h));
}

#[test]
fn ejemplo_editable_con_motor_real() {
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(Box::new(motor), Opciones::default());
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 5);
    assert!(h.query_by_label("Deshacer").is_none());
    h.get_by_label("¿Cómo cambia la media al filtrar?").click();
    for (umbral, esperado) in [("", Some((6., 3))), ("6", Some((7., 2))), ("10", None)] {
        if !umbral.is_empty() {
            escribir_numero(&mut h, "Umbral", umbral);
        }
        let limite = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            pasos(&mut h, 3);
            let mut valores = h
                .state()
                .doc
                .pasos
                .iter()
                .filter(|p| p.op.es_media())
                .map(|p| h.state().estado(&p.id));
            let base = valores.next();
            let filtrada = valores.next();
            if matches!(
                base,
                Some(EstadoPaso::Vigente(c::Step::Mean {
                    value: 5.,
                    n: 4,
                    ..
                }))
            ) && match esperado {
                Some(par) => {
                    matches!(filtrada,Some(EstadoPaso::Vigente(c::Step::Mean{value,n,..})) if (value,n)==par)
                }
                None => matches!(filtrada, Some(EstadoPaso::Error(_))),
            } {
                break;
            }
            assert!(std::time::Instant::now() < limite, "{base:?} {filtrada:?}");
        }
        if umbral.is_empty() {
            pasos(&mut h, 5);
            captura(&mut h, "ejemplo-editable");
            for paso in &h.state().doc.pasos {
                let [x, y] = h.state().disp.posiciones[&paso.id];
                let rect = egui::Rect::from_min_size(
                    egui::pos2(x, y),
                    egui::vec2(
                        crate::documento::Disposicion::ANCHO,
                        crate::lienzo::alto(paso),
                    ),
                );
                assert!(
                    h.state().escena.contains_rect(rect),
                    "{rect:?} {:?}",
                    h.state().escena
                );
            }
        }
    }

    // La carga es una edición reversible, incluidos los dos cambios de umbral.
    for _ in 0..3 {
        h.get_by_label("Deshacer").click();
        pasos(&mut h, 4);
    }
    assert!(h.state().doc.dataset.is_none());
    h.get_by_label("Rehacer").click();
    pasos(&mut h, 6);
    assert_eq!(h.state().doc.pasos.len(), 5);
    assert!(h.state().objetivo_vista().is_some());
}

#[test]
fn proyecto_portatil_con_motor_real() {
    fn abrir(opciones: Opciones) -> Harness<'static, App> {
        let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
        let mut app = App::nueva(Box::new(motor), opciones);
        app.sesion.agrupar = Duration::ZERO;
        Harness::builder()
            .with_size(egui::vec2(1440., 900.))
            .with_context_setup(tema::aplicar)
            .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app)
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("clase.tamiz");
    let destino = path.clone();
    let mut h = abrir(Opciones {
        guardar_como: Some(Box::new(move || Some(destino.clone()))),
        ..Default::default()
    });
    pasos(&mut h, 4);
    h.get_by_label("¿Cómo cambia la media al filtrar?").click();
    pasos(&mut h, 14);
    escribir_numero(&mut h, "Umbral", "6");
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    pasos(&mut h, 10);
    assert!(h.state().sin_cambios());
    if let Ok(dir) = std::env::var("VS_UI_CAPTURAS") {
        std::fs::copy(&path, std::path::Path::new(&dir).join("medias.tamiz")).unwrap();
    }
    let pasos_guardados = h.state().doc.pasos.clone();
    let posiciones = h.state().disp.posiciones.clone();
    let pregunta = h.state().doc.pregunta.clone();
    drop(h);
    let mut h = abrir(Opciones {
        abrir_al_inicio: Some(path.clone()),
        ..Default::default()
    });
    for _ in 0..150 {
        h.step();
        if h.query_by_label("Abrir proyecto").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    pasos(&mut h, 3);
    h.get_by_label("Abrir proyecto").click();
    pasos(&mut h, 15);
    assert_eq!(h.state().doc.pasos, pasos_guardados);
    assert_eq!(h.state().disp.posiciones, posiciones);
    assert_eq!(h.state().doc.pregunta, pregunta);
    assert!(h.state().sin_cambios());
    let medias: Vec<_> = pasos_guardados
        .iter()
        .filter_map(|p| match h.state().estado(&p.id) {
            EstadoPaso::Vigente(c::Step::Mean { value, n, .. }) => Some((value, n)),
            _ => None,
        })
        .collect();
    assert_eq!(medias, [(5., 4), (7., 2)]);
    escribir_numero(&mut h, "Umbral", "4");
    assert!(!h.state().sin_cambios());
    let mut texto = std::fs::read_to_string(path).unwrap();
    let incompleto = dir.path().join("incompleto.tamiz");
    std::fs::write(
        &incompleto,
        texto.lines().take(4).collect::<Vec<_>>().join("\n"),
    )
    .unwrap();
    let anterior = h.state().doc.clone();
    h.state_mut().abrir_archivo(incompleto);
    pasos(&mut h, 10);
    h.get_by_label("Abrir proyecto").click();
    pasos(&mut h, 8);
    assert_eq!(h.state().doc, anterior);

    texto = texto.replacen("\"version\":1", "\"version\":999", 1);
    let rota = dir.path().join("rota.tamiz");
    std::fs::write(&rota, texto).unwrap();
    let antes = h.state().doc.clone();
    h.state_mut().abrir_archivo(rota);
    pasos(&mut h, 10);
    h.get_by_label("Abrir proyecto").click();
    pasos(&mut h, 8);
    assert_eq!(h.state().doc, antes);
}

#[test]
fn inspeccionar_descartes_y_grafico() {
    let (mut h, _) = banco((1440., 900.));
    construir_con_raton(&mut h);
    let id = paso_de(&h, "filter", 0).unwrap();
    h.state_mut().seleccionar(Some(id));
    pasos(&mut h, 6);
    h.get_by_label("Ver por qué se excluyeron").click();
    pasos(&mut h, 8);
    assert!(h.query_by_label("Excluida · falta el dato").is_some());
    assert!(h.query_by_label("Excluida · 2 < 4").is_some());
    captura(&mut h, "descartes");
    h.get_by_label("Gráfico").click();
    pasos(&mut h, 6);
    assert!(h.query_by_label_contains("4 de 5 filas visibles").is_some());
    elegir(&mut h, "Seleccionar fila", "Fila 4");
    assert_eq!(h.state().grafico.fila, Some(4));
    captura(&mut h, "grafico");
    h.get_by_label("Ver en tabla").click();
    pasos(&mut h, 5);
    assert!(!h.state().grafico.abierto);
    assert_eq!(h.state().grafico.fila, Some(4));
}

fn arrastrar(h: &mut Harness<'_, App>, inicio: egui::Pos2, fin: egui::Pos2) {
    let boton = |pos, pressed| egui::Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(inicio));
    h.step();
    h.event(boton(inicio, true));
    h.step();
    for i in 1..=8 {
        h.event(egui::Event::PointerMoved(inicio.lerp(fin, i as f32 / 8.)));
        h.step();
    }
    h.event(boton(fin, false));
    pasos(h, 8);
}

#[test]
fn flujo_de_variables_y_tablas() {
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("variables.tamiz");
    let destino = path.clone();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            guardar_como: Some(Box::new(move || Some(destino.clone()))),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 5);
    h.get_by_label("Rectas y curvas").click();
    pasos(&mut h, 8);
    h.get_by_label("Usar estos datos").click();
    pasos(&mut h, 10);
    anadir(&mut h, "Tabla de datos", "Elegir variables");
    pasos(&mut h, 6);
    captura(&mut h, "variables");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Covarianza")
        .click();
    pasos(&mut h, 12);
    let id = h.state().sel.clone().unwrap();
    assert!(
        matches!(h.state().estado(&id),EstadoPaso::Vigente(c::Step::Pair{n:81,value,..}) if (value-16.605).abs()<1e-10),
        "{:?}",
        h.state().estado(&id)
    );
    captura(&mut h, "covarianza");
    let origen = h.get_by_label("Conectar curva").rect().center();
    let fin = h.get_by_label("Y · recta").rect().center();
    let tr = h.state().transformacion_lienzo;
    arrastrar(&mut h, tr * origen, tr * fin);
    assert!(
        matches!(h.state().estado(&id),EstadoPaso::Vigente(c::Step::Pair{value,..}) if value.abs()<1e-10),
        "{:?}",
        h.state().estado(&id)
    );
    clic_lienzo(&mut h, "Elegir variables. entrada");
    pasos(&mut h, 4);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Regresión lineal")
        .click();
    pasos(&mut h, 12);
    captura(&mut h, "puertos");
    let modelo = h.state().sel.clone().unwrap();
    let tr = h.state().transformacion_lienzo;
    assert!(h.state().doc.paso(&modelo).unwrap().entrada.is_none());
    let inicio = tr * h.get_by_label("Conectar entrada").rect().center();
    let destino = tr * h.get_by_label_contains("X · Predictoras").rect().center();
    arrastrar(&mut h, inicio, destino);
    let tr = h.state().transformacion_lienzo;
    let inicio = tr * h.get_by_label("Conectar recta").rect().center();
    let destino = tr * h.get_by_label_contains("Y · Predicha").rect().center();
    arrastrar(&mut h, inicio, destino);
    assert!(
        matches!(h.state().estado(&modelo),EstadoPaso::Vigente(c::Step::Model{report,..}) if report.rmse<1e-10),
        "{:?}",
        h.state().estado(&modelo)
    );
    captura(&mut h, "regresion");
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    pasos(&mut h, 12);
    assert!(h.state().sin_cambios());
    if let Ok(dir) = std::env::var("VS_UI_CAPTURAS") {
        std::fs::copy(&path, std::path::Path::new(&dir).join("variables.tamiz")).unwrap();
    }
    let tr = h.state().transformacion_lienzo;
    let inicio = tr * h.get_by_label("Conectar curva").rect().center();
    let destino = tr * h.get_by_label_contains("X · Predictoras").rect().center();
    arrastrar(&mut h, inicio, destino);
    assert!(
        h.query_by_label("X · Predictoras · entrada, curva")
            .is_some()
    );
    let antes = h.state().doc.clone();
    h.state_mut().abrir_archivo(ruta_scores().into());
    pasos(&mut h, 9);
    h.get_by_label("Añadir como otra tabla").click();
    pasos(&mut h, 6);
    captura(&mut h, "tablas");
    let pos = h.get_by_label("scores.csv").rect().center();
    let destino = h.state().transformacion_lienzo * h.state().escena.center();
    arrastrar(&mut h, pos, destino);
    assert_eq!(h.state().doc.dataset.as_ref().unwrap().filas, 5);
    h.get_by_label("Abrir tabla").click();
    pasos(&mut h, 10);
    assert_eq!(h.state().doc, antes);
}

#[test]
fn abrir_ejemplo_de_variables() {
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            abrir_al_inicio: Some(
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../ejemplos/variables.tamiz"
                )
                .into(),
            ),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    for _ in 0..150 {
        h.step();
        if h.query_by_label("Abrir proyecto").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    pasos(&mut h, 3);
    h.get_by_label("Abrir proyecto").click();
    pasos(&mut h, 15);
    assert_eq!(h.state().doc.pasos.len(), 4);
    assert!(
        matches!(h.state().estado("m3"), EstadoPaso::Vigente(c::Step::Pair{n:81,value,..}) if value.abs()<1e-10)
    );
    assert!(
        matches!(h.state().estado("c4"), EstadoPaso::Vigente(c::Step::Model{report,..}) if report.rmse<1e-10)
    );
    captura(&mut h, "ejemplo-variables");
    let tr = h.state().transformacion_lienzo;
    let inicio = tr * h.get_by_label("Conectar prediccion").rect().center();
    let destino = tr * (h.state().escena.left_bottom() + egui::vec2(20., -20.));
    arrastrar(&mut h, inicio, destino);
    let nueva = h.state().sel.clone().unwrap();
    assert_eq!(h.state().doc.columnas_salida(&nueva), ["prediccion"]);
    h.get_by_label("Desconectar prediccion").click();
    pasos(&mut h, 8);
    assert!(h.state().doc.columnas_salida(&nueva).is_empty());
}

#[test]
fn regresion_con_predictoras_y_tabla() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/prediccion.csv");
    let dir = tempfile::tempdir().unwrap();
    let archivo = dir.path().join("regresion.tamiz");
    let destino = archivo.clone();
    let csv = dir.path().join("elegidas.csv");
    let salida_csv = csv.clone();
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            exportar_csv: Some(Box::new(move |_| Some(salida_csv.clone()))),
            guardar_como: Some(Box::new(move || Some(destino.clone()))),
            abrir_al_inicio: Some(path.into()),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 12);
    h.get_by_label("Usar estos datos").click();
    pasos(&mut h, 10);
    anadir(&mut h, "Tabla de datos", "Elegir variables");
    pasos(&mut h, 6);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Regresión lineal")
        .click();
    pasos(&mut h, 12);
    let id = h.state().sel.clone().unwrap();
    let tr = h.state().transformacion_lienzo;
    assert!(h.state().doc.paso(&id).unwrap().entrada.is_none());
    for (col, rol) in [("curva", "Y · Predicha"), ("horas", "X · Predictoras")] {
        let tr = h.state().transformacion_lienzo;
        let inicio = tr * h.get_by_label(&format!("Conectar {col}")).rect().center();
        let fin = tr * h.get_by_label_contains(rol).rect().center();
        arrastrar(&mut h, inicio, fin);
    }
    let inicio = tr * h.get_by_label("Conectar practicas").rect().center();
    let fin = tr * h.get_by_label("X · Predictoras · horas").rect().center();
    arrastrar(&mut h, inicio, fin);
    let EstadoPaso::Vigente(c::Step::Model { report, .. }) = h.state().estado(&id) else {
        panic!()
    };
    let fit = report.fit.unwrap();
    assert_eq!(fit.df, 125);
    assert!((fit.r2.unwrap() - 0.3839338834).abs() < 1e-9);
    assert!((fit.adjusted.unwrap() - 0.3740768255).abs() < 1e-9);
    assert!((fit.f_test.unwrap().0 - 38.95015009).abs() < 1e-7);
    assert!((fit.f_test.unwrap().1 / 7.107350206e-14 - 1.).abs() < 1e-6);
    assert!((fit.terms[0].se - 1.9033689967).abs() < 1e-8);
    assert!((fit.terms[2].se - 0.2384309182).abs() < 1e-8);
    assert!((fit.terms[1].test.unwrap().1 - 0.62735951).abs() < 1e-7);
    h.event(egui::Event::PointerMoved(egui::pos2(5., 5.)));
    pasos(&mut h, 3);
    assert!((fit.terms[2].interval[0] - 1.6324787634).abs() < 1e-8);
    assert!((fit.terms[2].interval[1] - 2.5762475206).abs() < 1e-8);
    assert!(h.query_by_label("Valor p").is_some());
    captura(&mut h, "nodo");
    h.get_by_label("Datos y predicciones").click();
    pasos(&mut h, 6);
    assert!(h.state().ver_datos_del_nodo);
    h.get_by_label("Coeficientes").click();
    pasos(&mut h, 6);
    assert!(!h.state().ver_datos_del_nodo);
    h.get_by_label("Resumen de regresión").click();
    pasos(&mut h, 6);
    captura(&mut h, "resumen");
    h.get_by_label("Cerrar resumen").click();
    pasos(&mut h, 6);
    h.set_size(egui::vec2(1920., 1080.));
    pasos(&mut h, 8);
    let tr = h.state().transformacion_lienzo;
    assert!((tr.scaling - 1.).abs() < 0.001);
    h.get_by_label("Nueva tabla vacía").click();
    pasos(&mut h, 12);
    let salida = h.state().sel.clone().unwrap();
    assert!(h.state().doc.columnas_salida(&salida).is_empty());
    captura(&mut h, "vacia");
    for col in ["horas", "prediccion", "curva"] {
        let tr = h.state().transformacion_lienzo;
        let desde = tr * h.get_by_label(&format!("Conectar {col}")).rect().center();
        let hasta = tr * h.get_by_label("Conectar variable aquí").rect().center();
        arrastrar(&mut h, desde, hasta);
        assert!(
            h.state()
                .doc
                .columnas_salida(&salida)
                .contains(&col.to_owned()),
            "{col}: {:?}",
            h.state().doc.pasos
        );
    }
    assert_eq!(
        h.state().doc.columnas_salida(&salida),
        ["horas", "prediccion", "curva"]
    );
    assert_eq!(h.state().doc.pasos.len(), 4);
    h.event(egui::Event::PointerMoved(egui::pos2(5., 5.)));
    pasos(&mut h, 5);
    captura(&mut h, "tabla");
    h.get_by_label("Exportar").click();
    pasos(&mut h, 3);
    h.get_by_label("CSV (.csv)").click();
    pasos(&mut h, 12);
    let datos = std::fs::read_to_string(&csv).unwrap();
    assert_eq!(datos.lines().count(), 161);
    assert_eq!(datos.lines().next(), Some("horas,prediccion,curva"));
    for (a, b) in datos.lines().skip(1).zip(
        include_str!("../../../ejemplos/prediccion.csv")
            .lines()
            .skip(1),
    ) {
        let a: Vec<f64> = a.split(',').map(|x| x.parse().unwrap()).collect();
        let b: Vec<f64> = b.split(',').map(|x| x.parse().unwrap()).collect();
        assert_eq!([a[0], a[2]], [b[0], b[4]]);
        assert!((a[1] - (7.1204099115 + 0.1193916301 * b[0] + 2.1043631420 * b[1])).abs() < 1e-8);
    }
    if let Ok(dir) = std::env::var("VS_UI_CAPTURAS") {
        std::fs::copy(&csv, std::path::Path::new(&dir).join("ejemplo.csv")).unwrap();
    }
    assert!(!h.state().sin_cambios());
    h.state_mut().seleccionar(Some(id.clone()));
    pasos(&mut h, 6);
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    pasos(&mut h, 12);
    if let Ok(dir) = std::env::var("VS_UI_CAPTURAS") {
        std::fs::copy(&archivo, std::path::Path::new(&dir).join("regresion.tamiz")).unwrap();
    }
    h.event(egui::Event::PointerMoved(egui::pos2(5., 5.)));
    pasos(&mut h, 4);
    captura(&mut h, "completo");
    h.set_size(egui::vec2(1366., 768.));
    pasos(&mut h, 8);
    captura(&mut h, "portatil");
    for paso in &h.state().doc.pasos {
        let [x, y] = h.state().disp.posiciones[&paso.id];
        let tarjeta = egui::Rect::from_min_size(
            egui::pos2(x, y),
            egui::vec2(
                crate::documento::Disposicion::ANCHO,
                crate::lienzo::alto(paso),
            ),
        );
        assert!(h.state().escena.contains_rect(tarjeta));
    }
    assert!(h.state().transformacion_lienzo.scaling < 1.);
    h.set_size(egui::vec2(2560., 1440.));
    pasos(&mut h, 8);
    assert!((h.state().transformacion_lienzo.scaling - 1.).abs() < 0.001);
    captura(&mut h, "grande");
}

#[test]
fn reabrir_montaje_y_reordenar() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../ejemplos/construir-tabla.tamiz"
    );
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            abrir_al_inicio: Some(path.into()),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1920., 1080.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    for _ in 0..150 {
        h.step();
        if h.query_by_label("Abrir proyecto").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    pasos(&mut h, 3);
    h.get_by_label("Abrir proyecto").click();
    pasos(&mut h, 15);
    clic_lienzo(&mut h, "Construir tabla. horas");
    pasos(&mut h, 8);
    let id = h.state().sel.clone().unwrap();
    assert_eq!(
        h.state().doc.columnas_salida(&id),
        ["horas", "prediccion", "curva"]
    );
    assert!(matches!(
        h.state().estado(&id),
        EstadoPaso::Vigente(c::Step::Shaped {
            rows: 160,
            width: 3,
            ..
        })
    ));
    h.get_all_by_label("Bajar").next().unwrap().click();
    pasos(&mut h, 8);
    assert_eq!(
        h.state().doc.columnas_salida(&id),
        ["prediccion", "horas", "curva"]
    );
}

#[test]
fn datos_mixtos() {
    let dir = tempfile::tempdir().unwrap();
    let demo = dir.path().join("series.csv");
    std::fs::write(
        &demo,
        "geo,TIME_PERIOD,OBS_VALUE\nAlbania,2016,10420.1\nAustria,2016,300\nAlbania,2017,10762.2\n",
    )
    .unwrap();
    let esperado = 3;
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            abrir_al_inicio: Some(demo),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 16);
    captura(&mut h, "revision");
    h.get_by_label("Usar estos datos").click();
    pasos(&mut h, 14);
    assert_eq!(h.state().doc.dataset.as_ref().unwrap().filas, esperado);
    assert_eq!(h.state().doc.etiquetas("geo").unwrap()[0], "Albania");
    captura(&mut h, "datos");
    anadir(&mut h, "Tabla de datos", "Filtrar filas");
    pasos(&mut h, 6);
    elegir(&mut h, "Columna TIME_PERIOD", "geo");
    pasos(&mut h, 10);
    elegir(&mut h, "Valor de categoría", "Austria");
    pasos(&mut h, 10);
    let objetivo = h.state().sel.clone().unwrap();
    let num = 1;
    assert!(
        matches!(h.state().estado(&objetivo),EstadoPaso::Vigente(c::Step::Filter{rows,..}) if rows==num),
        "{:?}",
        h.state().estado(&objetivo)
    );
    captura(&mut h, "filtro");
    h.get_by_label("+ Añadir condición").click();
    pasos(&mut h, 6);
    escribir_numero(&mut h, "Umbral", "2017");
    pasos(&mut h, 10);
    assert!(
        matches!(
            h.state().estado(&objetivo),
            EstadoPaso::Vigente(c::Step::Filter {
                rows: 0,
                excluded_false: 3,
                ..
            })
        ),
        "{:?}",
        h.state().estado(&objetivo)
    );
    elegir(&mut h, "Valor de categoría", "Albania");
    pasos(&mut h, 8);
    assert!(matches!(
        h.state().estado(&objetivo),
        EstadoPaso::Vigente(c::Step::Filter {
            rows: 1,
            excluded_false: 2,
            ..
        })
    ));
    captura(&mut h, "filtro_y");
    h.get_all_by_label("Quitar condición")
        .last()
        .unwrap()
        .click();
    pasos(&mut h, 8);
    assert!(matches!(
        h.state().estado(&objetivo),
        EstadoPaso::Vigente(c::Step::Filter { rows: 2, .. })
    ));
}

#[test]
fn arrastre_pib() {
    let dir = tempfile::tempdir().unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ramas.tamiz");
    let archivo = dir.path().join("listo.tamiz");
    let csv = dir.path().join("pares.csv");
    let abrir = |path: std::path::PathBuf| {
        let salida = archivo.clone();
        let exportar = csv.clone();
        let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
        let mut app = App::nueva(
            Box::new(motor),
            Opciones {
                guardar_como: Some(Box::new(move || Some(salida.clone()))),
                exportar_csv: Some(Box::new(move |_| Some(exportar.clone()))),
                abrir_al_inicio: Some(path),
                ..Default::default()
            },
        );
        app.sesion.agrupar = Duration::ZERO;
        let mut h = Harness::builder()
            .with_step_dt(0.025)
            .with_size(egui::vec2(1920., 1080.))
            .with_context_setup(tema::aplicar)
            .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
        esperar(&mut h, "Abrir proyecto");
        h.get_by_label("Abrir proyecto").click();
        pasos(&mut h, 20);
        h
    };
    let mut h = abrir(path.into());
    let tr = h.state().transformacion_lienzo;
    let desde = tr
        * h.get_all_by_label("Conectar OBS_VALUE")
            .map(|v| v.rect().center())
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap();
    let hasta = tr
        * h.get_by_label("X · Predictoras · TIME_PERIOD")
            .rect()
            .center();
    arrastrar(&mut h, desde, hasta);
    pasos(&mut h, 12);
    captura(&mut h, "pib1");
    assert!(h.state().doc.paso("c6").unwrap().op.enlace().is_some());
    assert!(!matches!(h.state().estado("c6"), EstadoPaso::Vigente(_)));
    elegir(&mut h, "Unidad común", "Current prices, million euro");
    pasos(&mut h, 20);
    captura(&mut h, "pib");
    for (rol, nombre) in [
        ("X · Predictoras", "PIB Alemania"),
        ("Y · Predicha", "PIB España"),
    ] {
        clic_lienzo(&mut h, rol);
        clic_lienzo(&mut h, rol);
        pasos(&mut h, 4);
        assert!(h.state().renombrar.is_some());
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.event(egui::Event::Text(nombre.into()));
        pasos(&mut h, 3);
        h.get_by_label("Aplicar nombre").click();
        pasos(&mut h, 12);
    }
    captura(&mut h, "pib_alias");
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    pasos(&mut h, 18);

    let mut h = abrir(archivo.clone());
    let EstadoPaso::Vigente(c::Step::Model { report, rows, .. }) = h.state().estado("c6") else {
        panic!("{:?}", h.state().estado("c6"))
    };
    assert_eq!(rows, 10);
    let fit = report.fit.unwrap();
    assert_eq!(fit.terms.len(), 2);
    assert!((fit.r2.unwrap() - 1.).abs() < 1e-10);
    h.get_by_label("Exportar").click();
    pasos(&mut h, 3);
    h.get_by_label("CSV (.csv)").click();
    pasos(&mut h, 16);
    let datos = std::fs::read_to_string(&csv).unwrap();
    assert_eq!(datos.lines().count(), 11);
    assert!(
        datos
            .lines()
            .next()
            .unwrap()
            .ends_with("PIB España,PIB Alemania,prediccion")
    );
    let mut doc = h.state().doc.clone();
    assert!(doc.reconectar("t5", "c6").is_err());
    assert!(doc.eliminar("t5", false).contains(&"c6".to_owned()));
    h.get_by_label("Desconectar entradas").click();
    pasos(&mut h, 8);
    let p = h.state().doc.paso("c6").unwrap();
    assert!(p.entrada.is_none() && p.pendiente());
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    pasos(&mut h, 16);
    let mut h = abrir(archivo.clone());
    assert!(h.state().doc.paso("c6").unwrap().pendiente());
    for (rol, alemania) in [("X · Predictoras", true), ("Y · Predicha", false)] {
        let tr = h.state().transformacion_lienzo;
        let desde = tr
            * h.get_all_by_label("Conectar OBS_VALUE")
                .map(|v| v.rect().center())
                .max_by(|a, b| {
                    if alemania {
                        a.y.total_cmp(&b.y)
                    } else {
                        b.y.total_cmp(&a.y)
                    }
                })
                .unwrap();
        let hasta = tr * h.get_by_label_contains(rol).rect().center();
        arrastrar(&mut h, desde, hasta);
    }
    elegir(&mut h, "Unidad común", "Current prices, million euro");
    pasos(&mut h, 10);
    assert!(
        matches!(
            h.state().estado("c6"),
            EstadoPaso::Vigente(c::Step::Model { rows: 10, .. })
        ),
        "{:?}",
        h.state().estado("c6")
    );
    assert_eq!(
        h.state().doc.paso("c6").unwrap().entrada.as_deref(),
        Some("t3")
    );

    let tr = h.state().transformacion_lienzo;
    let pos = tr
        * h.get_all_by_label("Conectar OBS_VALUE")
            .map(|v| v.rect().center())
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap();
    for _ in 0..2 {
        h.event(egui::Event::PointerMoved(pos));
        h.step();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.step();
        }
    }
    pasos(&mut h, 4);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text("España".into()));
    pasos(&mut h, 3);
    h.get_by_label("Aplicar nombre").click();
    pasos(&mut h, 14);
    assert!(
        h.state()
            .doc
            .columnas_salida("t3")
            .contains(&"España".into())
    );
    assert!(
        h.state()
            .doc
            .columnas_salida("t5")
            .contains(&"OBS_VALUE".into())
    );
    assert!(
        matches!(
            h.state().estado("c6"),
            EstadoPaso::Vigente(c::Step::Model { rows: 10, .. })
        ),
        "{:?}",
        h.state().estado("c6")
    );
}

#[test]
fn copiar_pegar_paso() {
    let (mut h, _) = banco((1440., 960.));
    abrir_scores_con_raton(&mut h);
    anadir(&mut h, "Tabla de datos", "Filtrar filas");
    pasos(&mut h, 6);
    let id = h.state().sel.clone().unwrap();
    let original = h.state().doc.paso(&id).unwrap().clone();
    clic_lienzo(&mut h, "Filtrar filas.");
    pasos(&mut h, 3);
    h.event(egui::Event::Copy);
    pasos(&mut h, 2);
    h.state_mut()
        .seleccionar(Some(original.entrada.clone().unwrap()));
    h.event(egui::Event::Paste(format!("Tamiz · {id}")));
    pasos(&mut h, 6);
    let copia = h.state().doc.paso(h.state().sel.as_ref().unwrap()).unwrap();
    assert_ne!(copia.id, id);
    assert_eq!(copia.entrada, original.entrada);
    assert_eq!(copia.op, original.op);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    pasos(&mut h, 4);
    assert_eq!(h.state().doc.pasos.len(), 2);
    h.state_mut()
        .crear_paso(&crate::app::Destino::Despues(id), "linear");
    pasos(&mut h, 5);
    h.key_press_modifiers(Modifiers::COMMAND, Key::C);
    pasos(&mut h, 3);
    h.key_press_modifiers(Modifiers::COMMAND, Key::V);
    pasos(&mut h, 4);
    assert_eq!(
        h.state().doc.pasos.iter().filter(|p| p.pendiente()).count(),
        2
    );
}

#[test]
fn biblioteca_modelos() {
    let (mut h, _) = banco((1440., 1000.));
    abrir_scores_con_raton(&mut h);
    h.get_by_label("Modelos").click();
    pasos(&mut h, 6);
    captura(&mut h, "familias");
    assert!(h.query_by_label("+ Red de dos capas").is_none());
    for (_, op, _) in crate::catalogo::MODELOS {
        let nombre = format!("+ {}", crate::catalogo::nombre_aritmetica(*op));
        let button = h.get_by_role_and_label(egui::accesskit::Role::Button, &nombre);
        button.scroll_to_me();
        pasos(&mut h, 6);
        h.get_by_role_and_label(egui::accesskit::Role::Button, &nombre)
            .click();
        pasos(&mut h, 5);
        let sel = h.state().sel.as_ref().unwrap();
        let p = h.state().doc.paso(sel).unwrap();
        assert!(
            p.pendiente()
                && matches!(p.op,crate::documento::Operacion::Calcular{operador,..} if operador==*op),
            "{nombre}: {:?}",
            p.op
        );
    }
    captura(&mut h, "familias_nodos");
}

#[test]
fn iris_multinomial() {
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            abrir_al_inicio: Some(
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/iris.tamiz").into(),
            ),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1650., 1080.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    esperar(&mut h, "Abrir proyecto");
    h.get_by_label("Abrir proyecto").click();
    pasos(&mut h, 20);
    let EstadoPaso::Vigente(c::Step::Model { report, .. }) = h.state().estado("c3") else {
        panic!("{:?}", h.state().estado("c3"))
    };
    let m = report.multiclass.unwrap();

    assert_eq!(report.validation, 30);
    assert_eq!(m.labels, ["setosa", "versicolor", "virginica"]);
    assert_eq!(
        m.counts,
        vec![vec![10, 0, 0], vec![0, 10, 0], vec![0, 0, 10]]
    );
    h.get_by_label("Modelos").click();
    pasos(&mut h, 6);
    captura(&mut h, "iris");
}

#[test]
fn tabla_prediccion_y_pais() {
    let tmp = tempfile::tempdir().unwrap();
    let real = std::env::var_os("TAMIZ_PROYECTO_PRUEBA");
    let original = real
        .clone()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ramas.tamiz").into());
    let carpeta = std::env::var_os("TAMIZ_SALIDA_PRUEBA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| tmp.path().into());
    let archivo = carpeta.join("PIB.tamiz");
    let abrir = |path: std::path::PathBuf| {
        let salida = archivo.clone();
        let dir = carpeta.clone();
        let mut app = App::nueva(
            Box::new(vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap()),
            Opciones {
                guardar_como: Some(Box::new(move || Some(salida.clone()))),
                exportar_csv: Some(Box::new(move |ext| Some(dir.join(format!("PIB.{ext}"))))),
                abrir_al_inicio: Some(path),
                ..Default::default()
            },
        );
        app.sesion.agrupar = Duration::ZERO;
        let mut h = Harness::builder()
            .with_step_dt(0.025)
            .with_size(egui::vec2(1920., 1080.))
            .with_context_setup(tema::aplicar)
            .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
        pasos(&mut h, 25);
        h.get_by_label("Abrir proyecto").click();
        pasos(&mut h, 26);
        h
    };
    let mut h = abrir(original);
    if real.is_none() {
        let tr = h.state().transformacion_lienzo;
        let desde = tr
            * h.get_all_by_label("Conectar OBS_VALUE")
                .map(|v| v.rect().center())
                .max_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap();
        let hasta = tr
            * h.get_by_label_contains("X · Predictoras · TIME_PERIOD")
                .rect()
                .center();
        arrastrar(&mut h, desde, hasta);
        pasos(&mut h, 10);
        elegir(&mut h, "Unidad común", "Current prices, million euro");
        pasos(&mut h, 18);
        let tr = h.state().transformacion_lienzo;
        let desde = tr
            * h.get_all_by_label("Conectar X2")
                .map(|v| v.rect().center())
                .max_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap();
        let hasta = tr * h.get_by_label_contains("X · Predictoras ·").rect().center();
        arrastrar(&mut h, desde, hasta);
        pasos(&mut h, 18);
    }
    let EstadoPaso::Vigente(c::Step::Model { report, .. }) = h.state().estado("c6") else {
        panic!("{:?}", h.state().estado("c6"))
    };
    if real.is_none() {
        assert_eq!(report.coefficients.len(), 2);
        assert_eq!(report.fit.as_ref().unwrap().adjusted, Some(1.));
    }
    let (a, b) =
        crate::copiar::Tabla::coeficientes("PIB España", &report).render(false, &h.state().formato);
    let html = if a.contains("<table") { a } else { b };
    assert_eq!(html.matches("<table").count(), 1);
    assert!(!html.contains("Fila en página"));
    std::fs::write(
        carpeta.join("modelo.html"),
        format!("<meta charset=utf-8>{html}"),
    )
    .unwrap();
    h.get_by_label("Nueva tabla vacía").click();
    pasos(&mut h, 12);
    let id = h.state().sel.clone().unwrap();
    for col in ["prediccion", "geo", "TIME_PERIOD"] {
        let tr = h.state().transformacion_lienzo;
        let desde = tr
            * h.get_all_by_label(&format!("Conectar {col}"))
                .map(|v| v.rect().center())
                .max_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap();
        let hasta = tr * h.get_by_label("Conectar variable aquí").rect().center();
        arrastrar(&mut h, desde, hasta);
        pasos(&mut h, 12);
        if col == "geo" {
            assert_eq!(h.state().doc.paso(&id).unwrap().enlaces.len(), 1);
        }
    }
    captura(&mut h, "tabla-pib");
    h.state_mut().guardar();
    pasos(&mut h, 25);
    let mut h = abrir(archivo.clone());
    assert!(
        matches!(
            h.state().estado(&id),
            EstadoPaso::Vigente(c::Step::Shaped {
                rows: 10,
                width: 3,
                ..
            })
        ),
        "{:?}",
        h.state().estado(&id)
    );
    for ext in ["csv", "dta", "rds", "sav", "xlsx"] {
        if real.is_none() && ext != "csv" {
            continue;
        }
        h.state_mut().exportar_nodo(&id, ext);
        for _ in 0..500 {
            h.step();
            if !h.state().guardando() {
                break;
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        assert!(carpeta.join(format!("PIB.{ext}")).exists(), "{ext}");
    }
    let csv = std::fs::read_to_string(carpeta.join("PIB.csv")).unwrap();
    assert_eq!(csv.lines().count(), 11);
    assert!(
        csv.lines().skip(1).all(|l| l.contains(",Germany,")),
        "{csv}"
    );
}

#[test]
fn idiomas_y_version() {
    let (mut h, _) = banco((1024., 720.));
    h.state_mut().selector = Some(Box::new(|| None));
    pasos(&mut h, 5);
    h.get_by_label("English").click();
    pasos(&mut h, 5);
    h.get_by_label("Open Excel, CSV or project");
    captura(&mut h, "welcome");
    h.get_by_label("Dark mode").click();
    pasos(&mut h, 6);
    captura(&mut h, "dark-welcome");
    h.get_by_label("Examples").click();
    pasos(&mut h, 8);
    h.get_by_label("Light mode").click();
    pasos(&mut h, 6);
    h.get_by_label("About Tamiz").click();
    pasos(&mut h, 6);
    h.get_by_label("Developed by Daniel Pérez-Troncoso");
    h.get_by_label("danielpereztr.github.io");
    captura(&mut h, "about");
    h.get_by_label("Close").click();
    pasos(&mut h, 4);
    h.get_by_label("Español").click();
    pasos(&mut h, 4);
    h.get_by_label("Abrir Excel, CSV o proyecto");
}

#[test]
fn calcular_solo_la_salida_y_conservar_por_arrastre() {
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("salida.csv");
    let destino = csv.clone();
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            exportar_csv: Some(Box::new(move |_| Some(destino.clone()))),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1640., 1000.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 6);
    abrir_con_raton(&mut h, &ruta_aciertos());
    anadir(&mut h, "Tabla de datos", "Elegir variables");
    let t = h.state().sel.clone().unwrap();
    h.state_mut()
        .crear_paso(&crate::app::Destino::Despues(t), "derive");
    pasos(&mut h, 15);
    let id = h.state().sel.clone().unwrap();
    let salida = h.state().doc.columnas_salida(&id);
    assert_eq!(salida.len(), 1);
    let tr = h.state().transformacion_lienzo;
    let desde = tr * h.get_by_label("Conectar aciertos").rect().center();
    let hasta = tr
        * h.get_by_label(&format!("Conectar {}", salida[0]))
            .rect()
            .center();
    arrastrar(&mut h, desde, hasta);
    pasos(&mut h, 10);
    assert_eq!(h.state().doc.columnas_salida(&id), ["aciertos", &salida[0]]);
    h.state_mut().exportar_nodo(&id, "csv");
    pasos(&mut h, 15);
    let out = std::fs::read_to_string(csv).unwrap();
    assert_eq!(
        out.lines().next().unwrap(),
        format!("aciertos,{}", salida[0])
    );
    assert_eq!(out.lines().count(), 13);
}

#[test]
fn excel_elegir_celdas() {
    let ruta =
        std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/encuesta.xlsx"));
    let dir = tempfile::tempdir().unwrap();
    let proyecto = dir.path().join("seleccion.tamiz");
    let destino = proyecto.clone();
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            guardar_como: Some(Box::new(move || Some(destino.clone()))),
            selector_archivo: Some(Box::new(move || Some(ruta.clone()))),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 900.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 5);
    h.get_by_label("Abrir Excel, CSV o proyecto").click();
    esperar(&mut h, "Vista previa de Excel");
    captura(&mut h, "excel");
    let origen = h.get_by_label("Vista previa de Excel").rect().min;
    let celda = origen + egui::vec2(64. + 116. * 1.5, 27. * 2.5);
    arrastrar(&mut h, celda, celda);
    pasos(&mut h, 4);
    h.get_by_label("B2");
    h.get_by_label("55 filas de datos · 18 columnas");
    h.get_by_label("Punto (1.25)").click();
    pasos(&mut h, 4);
    arrastrar(
        &mut h,
        origen + egui::vec2(64. + 116. * 1.5, 27. * 2.5),
        origen + egui::vec2(64. + 116. * 4.5, 27. * 8.5),
    );
    captura(&mut h, "rango");
    h.get_by_label("6 filas de datos · 4 columnas");
    h.get_by_label("Primera fila como nombres de columna")
        .click();
    pasos(&mut h, 4);
    h.get_by_label("7 filas de datos · 4 columnas");
    h.get_by_label("Primera fila como nombres de columna")
        .click();
    pasos(&mut h, 4);
    escribir_numero(&mut h, "Rango de celdas", "B2: Q55");
    h.get_by_label("53 filas de datos · 16 columnas");
    captura(&mut h, "excel55");
    h.set_pixels_per_point(1.5);
    pasos(&mut h, 6);
    captura(&mut h, "excel-960");
    h.get_by_label("Importar selección").click();
    for _ in 0..120 {
        h.step();
        if h.state()
            .doc
            .dataset
            .as_ref()
            .is_some_and(|d| d.filas == 53)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    pasos(&mut h, 6);
    let d = h.state().doc.dataset.as_ref().unwrap();
    assert_eq!(d.filas, 53);
    assert_eq!(d.columnas.len(), 16);
    assert_eq!(d.columnas[0].nombre, "Alumno");
    assert_eq!(d.columnas[15].nombre, "Ítem 8");
    h.state_mut().guardar();
    for _ in 0..120 {
        h.step();
        if !h.state().guardando() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let contenido = std::fs::read_to_string(&proyecto).unwrap();
    assert_eq!(contenido.lines().count(), 55);
    assert!(!contenido.contains("Encuesta de práctica"));
    assert!(
        contenido
            .lines()
            .nth(2)
            .unwrap()
            .starts_with("1,B,19,2,4.5,")
    );
    assert!(contenido.lines().nth(7).unwrap().starts_with("6,A,,"));
    assert!(contenido.lines().last().unwrap().starts_with("53,B,"));
    if let Some(dir) = std::env::var_os("VS_UI_CAPTURAS") {
        std::fs::copy(
            &proyecto,
            std::path::Path::new(&dir).join("seleccion.tamiz"),
        )
        .unwrap();
    }
    h.set_pixels_per_point(1.);
    pasos(&mut h, 5);
    h.state_mut().examinar();
    esperar(&mut h, "Vista previa de Excel");
    elegir(&mut h, "Hoja", "Vacía");
    esperar(&mut h, "Esta hoja está vacía.");
    elegir(&mut h, "Hoja", "Sin títulos");
    esperar(&mut h, "Vista previa de Excel");
    h.get_by_label("Primera fila como nombres de columna")
        .click();
    pasos(&mut h, 4);
    h.get_by_label("7 filas de datos · 2 columnas");
    h.get_by_label("Sustituir la tabla actual").click();
    for _ in 0..120 {
        h.step();
        if h.state().doc.dataset.as_ref().is_some_and(|d| d.filas == 7) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    pasos(&mut h, 6);
    let d = h.state().doc.dataset.as_ref().unwrap();
    assert_eq!(d.filas, 7);
    assert_eq!(d.columnas[0].nombre, "C");
    assert_eq!(d.columnas[1].nombre, "D");
    h.state_mut().abrir_archivo(proyecto);
    esperar(&mut h, "Abrir proyecto");
    pasos(&mut h, 10);
    captura(&mut h, "reabrir-previo");
    h.get_by_label("Abrir proyecto").click();
    pasos(&mut h, 10);
    captura(&mut h, "reabierto");
    assert_eq!(h.state().doc.dataset.as_ref().unwrap().filas, 53);
}

#[test]
fn contraste_visual() {
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            abrir_al_inicio: Some(
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/contrastes.csv").into(),
            ),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    esperar(&mut h, "Usar estos datos");
    h.get_by_label("Usar estos datos").click();
    pasos(&mut h, 10);
    anadir(&mut h, "Tabla de datos", "Contraste de hipótesis");
    esperar(&mut h, "Se rechaza H₀");
    for (text, expected) in [("-2,75", -2.75), ("3.125", 3.125)] {
        escribir_numero(&mut h, "Valor de H₀", text);
        let app = h.state();
        assert!(
            matches!(&app.doc.paso(app.sel.as_ref().unwrap()).unwrap().op,crate::documento::Operacion::Contraste(q) if q.null==expected)
        );
    }
    for (text, key, expected) in [
        ("-", Some(Key::Escape), 3.125),
        ("-1,5", Some(Key::Enter), -1.5),
        ("2", None, 2.0),
    ] {
        editar_numero(&mut h, "Valor de H₀", text);
        if let Some(key) = key {
            h.key_press(key);
        } else {
            h.get_by_label("Aplicar").click();
        }
        pasos(&mut h, 6);
        let app = h.state();
        assert!(app.borradores.is_empty());
        assert!(
            matches!(&app.doc.paso(app.sel.as_ref().unwrap()).unwrap().op,
            crate::documento::Operacion::Contraste(q) if q.null == expected)
        );
    }
    elegir(&mut h, "t de una muestra", "t · Welch");
    esperar(&mut h, "p = 0,0064");
    assert!(h.query_by_label("Pregunta").is_none());
    captura(&mut h, "contraste");
    h.get_by_label("<").click();
    pasos(&mut h, 10);
    let id = h.state().sel.clone().unwrap();
    assert!(
        matches!(h.state().estado(&id),EstadoPaso::Vigente(c::Step::Test{report,..}) if (report.p-0.003187605612670373).abs()<1e-10)
    );
}

#[test]
fn contrastes_proyecto() {
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(Box::new(motor), Opciones::default());
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 5);
    h.get_by_label("Contraste de hipótesis").click();
    esperar(&mut h, "Abrir proyecto");
    h.get_by_label("Abrir proyecto").click();
    esperar(&mut h, "p = 0,0064");
    assert!(h.query_by_label("Pregunta").is_none());
    for (id, expected) in [
        ("m2", 0.006375211225340746),
        ("m3", 0.02509339902701363),
        ("m4", 0.1025641025641025),
    ] {
        h.state_mut().seleccionar(Some(id.into()));
        pasos(&mut h, 10);
        assert!(
            matches!(h.state().estado(id),EstadoPaso::Vigente(c::Step::Test{report,..}) if (report.p-expected).abs()<1e-10)
        );
        if id == "m2" && std::env::var_os("VS_UI_CAPTURAS").is_some() {
            for (w, ht) in [(1920., 1080.), (1280., 800.), (1440., 960.)] {
                h.set_size(egui::vec2(w, ht));
                pasos(&mut h, 6);
                captura(&mut h, &format!("welch-{w}"));
                if w == 1280. {
                    h.get_by_label("Efecto").click();
                    pasos(&mut h, 5);
                    captura(&mut h, "welch-efecto");
                    h.get_by_label("Valor p").click();
                    pasos(&mut h, 4);
                }
            }
        }
        captura(&mut h, id);
    }
    let mut total = 0;
    for (_, methods) in crate::contrastes::grupos() {
        for &kind in methods {
            use c::TestKind::*;
            let x = if matches!(kind, Binomial | Proportions | Fisher | ChiSquare | McNemar) {
                "exito"
            } else {
                "antes"
            };
            let y = if kind.grouped() || kind.categorical() {
                "grupo"
            } else if kind == McNemar {
                "control"
            } else {
                "despues"
            };
            h.state_mut().editar(|doc| {
                doc.paso_mut("m4").unwrap().op =
                    crate::documento::Operacion::Contraste(c::Hypothesis {
                        kind,
                        x: x.into(),
                        y: y.into(),
                        tail: c::Tail::Both,
                        null: kind.reference().unwrap_or_default(),
                        alpha: 0.05,
                    });
            });
            esperar(&mut h, "Datos de entrada");
            assert!(
                matches!(
                    h.state().estado("m4"),
                    EstadoPaso::Vigente(c::Step::Test { .. })
                ),
                "{kind:?}"
            );
            if matches!(kind, Student | Spearman | ChiSquare | Wilcoxon | McNemar) {
                captura(&mut h, &format!("{kind:?}"));
            }
            total += 1;
        }
    }
    assert_eq!(total, 17);
}

#[test]
fn expandir_variables_y_contrastes() {
    let dir = tempfile::tempdir().unwrap();
    let archivo = dir.path().join("datos.csv");
    let cols = (1..=13)
        .map(|i| format!("var{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let rows = (1..=40)
        .map(|j| {
            (1..=13)
                .map(|i| (i * j).to_string())
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&archivo, format!("{cols}\n{rows}\n")).unwrap();
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            abrir_al_inicio: Some(archivo),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    esperar(&mut h, "Usar estos datos");
    esperar(&mut h, "13 · 26 · 39 · 52 · 65");

    h.get_by_label("Usar estos datos").click();
    pasos(&mut h, 8);
    anadir(&mut h, "Tabla de datos", "Elegir variables");
    pasos(&mut h, 6);
    clic_lienzo(&mut h, "Ver las 13 variables");
    pasos(&mut h, 6);
    h.get_by_label("Conectar var13");
    captura(&mut h, "expandido");
    clic_lienzo(&mut h, "Mostrar menos");
    pasos(&mut h, 5);
    assert!(h.query_by_label("Conectar var13").is_none());
    h.get_by_label("Contrastes").click();
    pasos(&mut h, 6);
    captura(&mut h, "pestana");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "t de una muestra")
        .click();
    esperar(&mut h, "Valor de H₀");
    escribir_numero(&mut h, "Valor de H₀", "20,25");
    esperar(&mut h, "Área azul = valor p");
    captura(&mut h, "una-muestra");
    clic_lienzo(&mut h, "Ver las 13 variables");
    pasos(&mut h, 8);
    let tr = h.state().transformacion_lienzo;
    let inicio = tr * h.get_by_label("Conectar var13").rect().center();
    let fin = tr * h.get_by_label("X · var1").rect().center();
    arrastrar(&mut h, inicio, fin);
    pasos(&mut h, 8);
    h.get_by_label("X · var13");
    captura(&mut h, "conectada13");
    clic_lienzo(&mut h, "Mostrar menos");
    pasos(&mut h, 5);
    h.get_by_label("X · var13");
}

#[test]
fn ramas_log_y_original() {
    use crate::{app::Destino, documento::Operacion};
    for (sibling, reverse) in [(true, false), (false, false), (false, true)] {
        let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
        let mut app = App::nueva(Box::new(motor), Opciones::default());
        app.sesion.agrupar = Duration::ZERO;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1660., 1000.))
            .with_context_setup(tema::aplicar)
            .build_ui_state(|ui, a: &mut App| a.mostrar(ui), app);
        pasos(&mut h, 5);
        abrir_con_raton(
            &mut h,
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/prediccion.csv"),
        );
        anadir(&mut h, "Tabla de datos", "Elegir variables");
        let select = h.state().sel.clone().unwrap();
        let source = h.state().doc.fuente().unwrap().id.clone();
        h.state_mut().crear_paso(
            &Destino::Despues(if sibling { source } else { select.clone() }),
            "derive",
        );
        let log = h.state().sel.clone().unwrap();
        h.state_mut().editar(|d| {
            if let Operacion::Calcular {
                columna,
                nombre,
                operador,
                ..
            } = &mut d.paso_mut(&log).unwrap().op
            {
                *columna = "nota".into();
                *nombre = "log(nota)".into();
                *operador = c::Arithmetic::Log;
            }
        });
        h.state_mut().crear_paso(&Destino::Despues(log), "linear");
        let id = h.state().sel.clone().unwrap();
        pasos(&mut h, 14);
        let mut edges = [("log(nota)", "Y · Predicha"), ("horas", "X · Predictoras")];
        if reverse {
            edges.reverse();
        }
        for (col, role) in edges {
            let tr = h.state().transformacion_lienzo;
            let a = tr * h.get_by_label(&format!("Conectar {col}")).rect().center();
            let b = tr * h.get_by_label_contains(role).rect().center();
            arrastrar(&mut h, a, b);
            pasos(&mut h, 8);
        }
        let app = h.state();
        assert!(
            matches!(app.estado(&id), EstadoPaso::Vigente(c::Step::Model { .. })),
            "{:?} {:?}",
            app.doc.paso(&id),
            app.estado(&id)
        );
        if reverse {
            tema::alternar(&h.ctx);
            pasos(&mut h, 8);
            captura(&mut h, "ramas-dark");
            tema::alternar(&h.ctx);
        }
    }
}

#[test]
fn studio_script() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ejemplos/prediccion.csv");
    let dir = tempfile::tempdir().unwrap();
    let archivo = dir.path().join("regresion.tamiz");
    let destino = archivo.clone();
    let csv = dir.path().join("elegidas.csv");
    let salida_csv = csv.clone();
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            exportar_csv: Some(Box::new(move |_| Some(salida_csv.clone()))),
            guardar_como: Some(Box::new(move || Some(destino.clone()))),
            abrir_al_inicio: Some(path.into()),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 12);
    h.get_by_label("Usar estos datos").click();
    pasos(&mut h, 10);

    let before = h.state().doc.clone();
    let base = before.fuente().unwrap().id.clone();
    for x in [
        "mean(horas)\nsystem(ls)",
        "lm(nota ~ horas + horas)",
        "filter(horas > NaN)",
        "mean(foo)",
    ] {
        assert!(crate::studio::code::plan(&before, &base, x).is_err());
    }
    let model = crate::studio::code::plan(&before, &base, "lm(nota ~ horas + practicas)").unwrap();
    assert_eq!(model.ids.len(), 2);
    assert_eq!(
        model.doc.columnas_salida(&model.ids[0]),
        ["horas", "nota", "practicas"]
    );
    assert_eq!(
        model.doc.paso(&model.ids[1]).unwrap().entrada.as_ref(),
        Some(&model.ids[0])
    );
    let script = "filter(horas > 0)\nlx <- log(horas)\nmean(lx)\nlm(nota ~ lx)";
    let plan = crate::studio::code::plan(&before, &base, script).unwrap();
    assert_eq!(plan.ids.len(), 4);
    h.get_by_label("Chat").click();
    pasos(&mut h, 5);
    captura(&mut h, "studio");
    h.state_mut().studio.fixture();
    pasos(&mut h, 4);
    h.get_by_label("Abrir chat").click();
    pasos(&mut h, 5);
    captura(&mut h, "chat");
    if std::env::var_os("TAMIZ_LIVE_DEMO").is_some() {
        h.state_mut().studio.prompt =
            "Sácale el máximo jugo a esta base de datos con los análisis más importantes que puedas encontrar.".into();
        pasos(&mut h, 4);
        h.get_by_label("Enviar").click();
        pasos(&mut h, 4);
        for _ in 0..900 {
            pasos(&mut h, 2);
            if let Some(answer) = h.state().studio.response() {
                let a = answer.as_ref().unwrap();
                if h.state().studio.finished() && !a.is_empty() {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let a = h.state().studio.response().unwrap().as_ref().unwrap();
        eprintln!("LIVE {a}");
        assert!(h.state().studio.details().is_some() && !a.is_empty());
        assert!(h.state().doc.pasos.len() >= before.pasos.len() + 3);
        captura(&mut h, "explore");
        return;
    }
    assert!(h.query_by_label("Código sin IA").is_none());
    assert!(h.query_by_label("API").is_none());
    let rev = h.state().sesion.revision();
    h.state_mut().studio.mock_reply(base.clone(), rev);
    pasos(&mut h, 4);
    captura(&mut h, "reply");
    if std::env::var_os("VS_UI_CAPTURAS").is_some() {
        tema::alternar(&h.ctx);
        pasos(&mut h, 5);
        captura(&mut h, "dark");
        tema::alternar(&h.ctx);
        pasos(&mut h, 5);
    }
    h.get_by_label("Revisar pasos").click();
    pasos(&mut h, 4);
    assert!(h.state().studio.script.contains("lm(nota ~ horas)"));
    h.get_by_label("‹ Chat").click();
    pasos(&mut h, 4);
    h.get_by_label("Nuevo chat").click();
    pasos(&mut h, 4);
    let selection = h.state().sel.clone();
    h.state_mut().studio.fake(&base,rev,selection,"RUN\nmedian(nota)\nmedian(horas)\nmedian(practicas)\nspearman(horas,nota)\nspearman(practicas,nota)\nspearman(curva,nota)");
    pasos(&mut h, 25);
    assert_eq!(h.state().doc.pasos.len(), 7);
    let bounds = crate::lienzo::encuadre(h.state()).unwrap();
    assert!(bounds.height() < 900.);
    if std::env::var_os("VS_UI_CAPTURAS").is_some() {
        std::thread::sleep(Duration::from_secs(1));
        pasos(&mut h, 5);
        captura(&mut h, "compact");
    }
    h.state_mut().deshacer();
    pasos(&mut h, 8);
    let rev = h.state().sesion.revision();
    let sel = h.state().sel.clone();
    for answer in [
        "Hola",
        "Ejemplo: mean(horas)",
        "RUN\nmean(horas)\nsystem(x)",
    ] {
        h.state_mut().studio.fake(&base, rev, sel.clone(), answer);
        pasos(&mut h, 4);
        assert_eq!(h.state().doc, before);
    }
    h.state_mut()
        .studio
        .fake(&base, rev, sel.clone(), "RUN\nmean(horas)");
    pasos(&mut h, 25);
    assert_eq!(h.state().doc.pasos.len(), before.pasos.len() + 1);
    let response = h.state().studio.response().unwrap().as_ref().unwrap();
    assert!(
        response.contains("5.01125") && response.contains("160"),
        "{response}"
    );
    h.state_mut().deshacer();
    pasos(&mut h, 10);
    assert_eq!(h.state().doc, before);
    h.state_mut()
        .studio
        .fake(&base, rev, sel, "RUN\nmean(horas)");
    pasos(&mut h, 5);
    assert_eq!(h.state().doc, before);
    h.get_by_label("Código").click();
    pasos(&mut h, 4);
    h.state_mut().studio.script = script.into();
    pasos(&mut h, 4);
    h.get_by_label("Ejecutar pasos · 4").click();
    pasos(&mut h, 22);
    assert_eq!(h.state().doc.pasos.len(), before.pasos.len() + 4);
    let EstadoPaso::Vigente(c::Step::Model { report, .. }) = h.state().estado(&plan.ids[3]) else {
        panic!(
            "model {:?} {:?} {:?}",
            plan.ids,
            h.state().sel,
            h.state().estado(&plan.ids[3])
        )
    };
    let img =
        crate::figura::render(&report, "Regresión lineal · nota ~ lx", &h.state().formato).unwrap();
    assert_eq!(img.len(), 1440 * 880 * 4);
    if std::env::var_os("TAMIZ_TEST_IMAGE").is_some() {
        let op = h.state().doc.paso(&plan.ids[3]).unwrap().visible();
        crate::figura::copiar(h.state_mut(), &report, &op);
        let back = h
            .state_mut()
            .clipboard
            .as_mut()
            .unwrap()
            .get_image()
            .unwrap();
        assert_eq!((back.width, back.height), (1440, 880));
        assert_eq!(back.bytes.as_ref(), img.as_slice());
    }
    assert!(img.iter().filter(|v| **v < 150).count() > 5000);
    h.state_mut().deshacer();
    assert_eq!(h.state().doc, before);
    assert_eq!(
        [0.0001, 0.001, 0.01, 0.05, 0.1].map(crate::copiar::stars),
        ["***", "**", "*", ".", ""]
    );
}

#[test]
fn supervivencia_r() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../ejemplos/supervivencia.csv"
    );
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(
        Box::new(motor),
        Opciones {
            abrir_al_inicio: Some(path.into()),
            ..Default::default()
        },
    );
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 12);
    h.get_by_label("Usar estos datos").click();
    pasos(&mut h, 10);

    let before = h.state().doc.clone();
    let base = before.fuente().unwrap().id.clone();

    for bad in [
        "cox(meses,evento)",
        "logrank(meses,evento,evento)",
        "km(meses,foo)",
    ] {
        assert!(crate::studio::code::plan(&before, &base, bad).is_err());
    }
    let plan=crate::studio::code::plan(&before,&base,"select(meses,evento,grupo,edad)\nkm(meses,evento)\nlogrank(meses,evento,grupo)\ncox(meses,evento,grupo,edad)").unwrap();
    h.state_mut().editar(|d| *d = plan.doc);
    for (i, id) in plan.ids.iter().enumerate().skip(1) {
        h.state_mut().seleccionar(Some(id.clone()));
        pasos(&mut h, 25);
        let state = h.state().estado(id);
        let EstadoPaso::Vigente(c::Step::Survival { survival: r, .. }) = state else {
            panic!("{state:?}")
        };
        assert_eq!((r.n, r.events, r.missing), (160, 100, 0));
        match i {
            1 => assert_eq!(r.curves.len(), 1),
            2 => {
                assert!((r.log_rank.unwrap() - 0.00230096138131).abs() < 1e-10);
                for (g, m, v) in [
                    (&r.curves[0], 9., 12.21279037),
                    (&r.curves[1], 21., 19.56210290),
                ] {
                    assert_eq!(g.median, Some(m));
                    assert!((g.rmst - v).abs() < 1e-7);
                }
                let a = r.curves[0].points.iter().find(|p| p.time == 6.).unwrap();
                assert_eq!(a.risk, 51);
                assert!((a.lower - 0.5571).abs() < 0.0001 && (a.upper - 0.7638).abs() < 0.0001);
                captura(&mut h, "logrank");
            }
            _ => {
                assert!((r.concordance.unwrap() - 0.6307405434204).abs() < 1e-10);
                for (t, hr, se, p) in [
                    (
                        &r.terms[0],
                        0.486478533795,
                        0.20987787817,
                        0.000596399494395,
                    ),
                    (
                        &r.terms[1],
                        1.030172851043,
                        0.00767104221582,
                        0.000106549600205,
                    ),
                ] {
                    assert!(
                        (t.ratio - hr).abs() < 1e-8
                            && (t.se - se).abs() < 1e-8
                            && (t.p - p).abs() < 1e-9
                    );
                }
                captura(&mut h, "cox");
            }
        }
    }

    h.state_mut().deshacer();
    pasos(&mut h, 10);
    h.get_by_label("Chat").click();
    pasos(&mut h, 5);
    h.state_mut().studio.fixture();
    pasos(&mut h, 4);
    h.get_by_label("Abrir chat").click();
    pasos(&mut h, 5);
    let rev = h.state().sesion.revision();
    let sel = h.state().sel.clone();
    h.state_mut().studio.fake(
        &base,
        rev,
        sel.clone(),
        "CONFIRM ¿La variable evento está codificada como 1 para evento y 0 para censura?",
    );
    pasos(&mut h, 5);
    h.get_by_label("Sí");
    h.get_by_label("No");
    h.get_by_label("Otra respuesta").click();
    pasos(&mut h, 3);
    h.state_mut().studio.fake(&base,rev,sel,"RUN\nselect(meses,evento,grupo,edad)\nlogrank(meses,evento,edad)\ncox(meses,evento,grupo,edad)\nquartiles(meses)");
    pasos(&mut h, 40);
    let answer = h.state().studio.response().unwrap().as_ref().unwrap();
    assert!(
        answer.contains("sin resultado")
            && answer.contains("HR_grupo = 0.486479")
            && answer.contains("Mediana = 9"),
        "{answer}"
    );
    h.state_mut().deshacer();
    pasos(&mut h, 8);
    let rev = h.state().sesion.revision();
    let sel = h.state().sel.clone();
    h.state_mut().studio.fake(&base,rev,sel,"RUN\nselect(meses,evento,grupo,edad)\nkm(meses,evento)\nlogrank(meses,evento,grupo)\ncox(meses,evento,grupo)\ncox(meses,evento,edad)\ncox(meses,evento,grupo,edad)\nquartiles(edad)\ncount_missing(edad)");
    pasos(&mut h, 50);
    let app = h.state();
    let mut disp = app.disp.clone();
    let ids = app
        .doc
        .pasos
        .iter()
        .map(|p| p.id.clone())
        .collect::<Vec<_>>();
    disp.agrupar_resultados(&app.doc, &ids, egui::vec2(1684., 850.));
    let mut right = 0f32;
    for (i, p) in app.doc.pasos.iter().enumerate() {
        let [x, y] = disp.posiciones[&p.id];
        right = right.max(x);
        for other in &app.doc.pasos[..i] {
            let [a, b] = disp.posiciones[&other.id];
            assert!(
                (a - x).abs() >= 230.
                    || b + crate::lienzo::alto(other) <= y
                    || y + crate::lienzo::alto(p) <= b
            );
        }
    }
    assert!(
        right - disp.posiciones[&base][0] >= 4. * 290.,
        "{:?}",
        disp.posiciones
    );
    let label = "Cox · grupo + edad\ngrupo p = 0,0006 · edad p = 0,0001";
    h.get_by_label(label).scroll_to_me();
    pasos(&mut h, 5);
    h.get_by_label(label).click();
    pasos(&mut h, 6);
    assert_eq!(
        h.state()
            .doc
            .paso(h.state().sel.as_ref().unwrap())
            .unwrap()
            .op
            .id_catalogo(),
        "cox"
    );
    captura(&mut h, "cox_link");
}
#[test]
fn modelos_supervivencia_vacios() {
    let (mut h, _) = banco((1440., 1000.));
    abrir_scores_con_raton(&mut h);
    h.get_by_label("Modelos").click();
    pasos(&mut h, 5);
    for id in ["km", "cox", "logrank"] {
        let name = format!("+ {}", crate::supervivencia::title(id));
        let role = egui::accesskit::Role::Button;
        h.get_by_role_and_label(role, &name).scroll_to_me();
        pasos(&mut h, 4);
        h.get_by_role_and_label(role, &name).click();
        pasos(&mut h, 6);
        let app = h.state();
        let p = app.doc.paso(app.sel.as_ref().unwrap()).unwrap();
        assert!(p.pendiente() && p.op.id_catalogo() == id);
        assert_eq!(
            app.doc
                .paso(p.entrada.as_ref().unwrap())
                .unwrap()
                .op
                .id_catalogo(),
            "select"
        );
        h.get_by_label("Explicación").click();
        pasos(&mut h, 3);
        h.get_by_label("Parámetros").click();
        pasos(&mut h, 3);
        h.state_mut().deshacer();
        pasos(&mut h, 4);
    }
}

#[test]
fn chat_sintetico() {
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let mut app = App::nueva(Box::new(motor), Opciones::default());
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 5);
    h.get_by_label("Generar datos con IA").click();
    pasos(&mut h, 6);
    h.state_mut().studio.fixture();
    pasos(&mut h, 4);
    h.get_by_label("Abrir chat").click();
    pasos(&mut h, 5);
    let rev = h.state().sesion.revision();
    h.state_mut()
        .studio
        .fake("", rev, None, "CONFIRM ¿Quieres simular una tabla?");
    pasos(&mut h, 5);
    h.get_by_label("Otra respuesta").click();
    pasos(&mut h, 3);
    h.key_press_modifiers(Modifiers::SHIFT, Key::Enter);
    pasos(&mut h, 3);
    assert_eq!(h.state().studio.prompt, "\n");
    let spec = r#"SYNTH {"name":"Muestra","rows":150,"seed":5,"columns":[{"name":"edad","type":"integer","min":18,"max":72},{"name":"grupo","type":"binary","p":0.5},{"name":"nota","type":"normal","mean":6,"sd":1.4}]}"#;
    h.state_mut().studio.fake("", rev, None, spec);
    pasos(&mut h, 35);
    let app = h.state();
    let d = app.doc.dataset.as_ref().unwrap();
    assert_eq!(d.filas, 150);
    assert!(d.nombre.starts_with("Simulada"));
    let id = app.doc.fuente().unwrap().id.clone();
    let rev = app.sesion.revision();
    let sel = app.sel.clone();
    h.state_mut().studio.fake(
        &id,
        rev,
        sel.clone(),
        r#"**Descripción de la muestra**

| Grupo | Media |
| --- | ---: |
| A | 5,2 |
| B | 6,3 |

La media es $\bar{x}$.

$$\frac{\sum_{i=1}^{n} x_i}{n}$$"#,
    );
    pasos(&mut h, 8);
    h.get_by_label("Copiar Markdown");
    captura(&mut h, "markdown");
    h.state_mut().studio.fake(&id, rev, sel, spec);
    pasos(&mut h, 32);
    assert_eq!(h.state().otros.len(), 1);
    assert_eq!(h.state().doc.fuente().unwrap().id, id);
}

#[test]
fn lote_cruce_y_limpieza() {
    let motor = vs_engine::LocalEngine::new(Arc::new(|| {})).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.csv");
    let b = dir.path().join("b.csv");
    std::fs::write(&a, "id,peso\n1,80\n2,7O\n3,60\n").unwrap();
    std::fs::write(&b, "id,edad\n2,55\n1,66\n").unwrap();
    let mut app = App::nueva(Box::new(motor), Opciones::default());
    app.sesion.agrupar = Duration::ZERO;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440., 960.))
        .with_context_setup(tema::aplicar)
        .build_ui_state(|ui, app: &mut App| app.mostrar(ui), app);
    pasos(&mut h, 5);
    h.state_mut().abrir_varios(vec![a, b], true);
    esperar(&mut h, "Cruzar tablas");
    h.get_by_label("Cruzar tablas").click();
    esperar(&mut h, "Crear tabla");
    captura(&mut h, "cruce");
    h.get_by_label("Crear tabla").click();
    pasos(&mut h, 35);
    assert_eq!(h.state().otros.len(), 2);
    let d = h.state().doc.dataset.as_ref().unwrap();
    assert_eq!(d.filas, 3);
    assert_eq!(d.columnas[2].nombre, "edad");
    assert_eq!(d.columnas[2].ausentes, 1);
    h.get_by_label("Convertir a número").click();
    esperar(&mut h, "Crear tabla");
    captura(&mut h, "limpieza");
    h.get_by_label("Dejar sin dato los valores sin corregir")
        .click();
    pasos(&mut h, 5);
    h.get_by_label("Crear tabla").click();
    pasos(&mut h, 35);
    assert_eq!(h.state().otros.len(), 3);
    let d = h.state().doc.dataset.as_ref().unwrap();
    assert_eq!(d.columnas[4].nombre, "peso_num");
    assert_eq!(d.columnas[4].ausentes, 1);
}
