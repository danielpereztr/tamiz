//! Paletas de Tamiz. El tema pertenece a la interfaz, no al proyecto.
use crate::iconos::Icono;
use crate::sesion::EstadoPaso;
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, RichText, Stroke, TextStyle, Visuals,
};
use vs_contract as c;

thread_local! { static OSCURO: std::cell::Cell<bool> = const {std::cell::Cell::new(false)}; }
pub fn oscuro() -> bool {
    OSCURO.get()
}
pub fn iniciar(ctx: &egui::Context) {
    let dark = crate::textos::preferencia()
        .and_then(|p| std::fs::read_to_string(p.with_file_name("theme")).ok())
        .as_deref()
        == Some("dark");
    OSCURO.set(dark);
    aplicar(ctx);
}
pub fn alternar(ctx: &egui::Context) {
    OSCURO.set(!oscuro());
    if !cfg!(test)
        && let Some(p) = crate::textos::preferencia()
    {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(
            p.with_file_name("theme"),
            if oscuro() { "dark" } else { "light" },
        );
    }
    aplicar(ctx);
    ctx.request_repaint();
}
pub fn tono(c: Color32) -> Color32 {
    if oscuro() {
        c.lerp_to_gamma(Color32::WHITE, 0.48)
    } else {
        c
    }
}
macro_rules! paleta {
    ($($name:ident: $light:expr, $dark:expr;)*) => { $(pub fn $name()-> Color32 {
        if oscuro(){let n:u32=$dark;Color32::from_rgb((n>>16)as u8,(n>>8)as u8,n as u8)}else{$light}
    })* };
}
paleta! {
fondo: Color32::from_rgb(0xF4, 0xF6, 0xF9), 0x111722;
panel: Color32::from_rgb(0xFF, 0xFF, 0xFF), 0x1b2331;
panel_hundido: Color32::from_rgb(0xF7, 0xF8, 0xFA), 0x222d3e;
lienzo: Color32::from_rgb(0xEE, 0xF1, 0xF5), 0x121a26;
rejilla: Color32::from_rgb(0xD5, 0xDA, 0xE1), 0x364256;
borde: Color32::from_rgb(0xD9, 0xDE, 0xE5), 0x374459;
borde_fuerte: Color32::from_rgb(0xB8, 0xC0, 0xCB), 0x54657c;
separador: Color32::from_rgb(0xE8, 0xEB, 0xF0), 0x314056;
texto: Color32::from_rgb(0x16, 0x20, 0x2B), 0xebf1fb;
texto_suave: Color32::from_rgb(0x52, 0x5E, 0x6D), 0xb4c2d7;
tenue: Color32::from_rgb(0x9A, 0xA4, 0xB1), 0x91a3bc;
acento: Color32::from_rgb(0x24, 0x57, 0xD6), 0x86adff;
acento_hover: Color32::from_rgb(0x1D, 0x4B, 0xBF), 0xa9c4ff;
acento_oscuro: Color32::from_rgb(0x17, 0x3D, 0x9E), 0xbcd4ff;
acento_suave: Color32::from_rgb(0xE8, 0xEE, 0xFC), 0x293e63;
acento_medio: Color32::from_rgb(0x9D, 0xB5, 0xF0), 0x506da8;
foco: Color32::from_rgb(0x24, 0x57, 0xD6), 0x8fb5ff;
deshabilitado: Color32::from_rgb(0xA9, 0xB3, 0xC2), 0x687991;
ok: Color32::from_rgb(0x1A, 0x7F, 0x37), 0x71d89b;
aviso: Color32::from_rgb(0x8A, 0x5A, 0x00), 0xf3bf65;
aviso_fondo: Color32::from_rgb(0xFF, 0xF5, 0xDB), 0x463721;
error: Color32::from_rgb(0xC4, 0x1E, 0x2A), 0xff9797;
error_fondo: Color32::from_rgb(0xFD, 0xEC, 0xEE), 0x4d2730;
resalte: Color32::from_rgb(0xFF, 0xF0, 0xB3), 0x544424;
columna_usada: Color32::from_rgb(0xEE, 0xF3, 0xFE), 0x283954;
cat_datos: Color32::from_rgb(0x47, 0x55, 0x69), 0xc0cfe6;
cat_transformar: Color32::from_rgb(0x5B, 0x45, 0xC8), 0xbcaaff;
cat_filtrar: Color32::from_rgb(0x0E, 0x6E, 0x66), 0x67d7c8;
cat_resumir: Color32::from_rgb(0xA1, 0x4A, 0x0B), 0xf5ac77;
}
pub fn color_categoria(categoria: c::Category) -> Color32 {
    match categoria {
        c::Category::Data => cat_datos(),
        c::Category::Transform => cat_transformar(),
        c::Category::Filter => cat_filtrar(),
        c::Category::Summary => cat_resumir(),
    }
}

/// Fondo muy suave del color de categoría (para el cuadro del icono).
pub fn tinte(color: Color32) -> Color32 {
    if oscuro() {
        return panel().lerp_to_gamma(color, 0.16);
    }
    let mezcla = |a: u8| ((a as u16 + 255 * 9) / 10) as u8;
    Color32::from_rgb(mezcla(color.r()), mezcla(color.g()), mezcla(color.b()))
}

// ── Tipografía ──────────────────────────────────────────────────────────
pub const CIFRA: &str = "cifra";
pub const TITULO: &str = "titulo";
pub const SECCION: &str = "seccion";
pub const EXPRESION: &str = "expresion";
pub const META: &str = "meta";

fn estilo(nombre: &'static str) -> TextStyle {
    TextStyle::Name(nombre.into())
}

/// Cifra de resultado: grande y con el color de texto principal.
pub fn cifra(texto: impl Into<String>) -> RichText {
    RichText::new(texto)
        .text_style(estilo(CIFRA))
        .color(self::texto())
}

/// Título de panel, tarjeta o ficha.
pub fn titulo(texto: impl Into<String>) -> RichText {
    RichText::new(texto)
        .text_style(estilo(TITULO))
        .color(self::texto())
}

/// Rótulo de sección en versalitas.
pub fn seccion(texto: &str) -> RichText {
    RichText::new(texto.to_uppercase())
        .text_style(estilo(SECCION))
        .color(texto_suave())
}

/// Expresión o fórmula en monoespaciada.
pub fn expresion(texto: impl Into<String>) -> RichText {
    RichText::new(texto)
        .text_style(estilo(EXPRESION))
        .color(self::texto())
}

/// Metadatos: recuentos, procedencia, notas.
pub fn meta(texto: impl Into<String>) -> RichText {
    RichText::new(texto)
        .text_style(estilo(META))
        .color(texto_suave())
}

pub fn fuente(nombre: &'static str) -> FontId {
    match nombre {
        CIFRA => FontId::new(30.0, FontFamily::Proportional),
        TITULO => FontId::new(16.0, FontFamily::Proportional),
        SECCION => FontId::new(11.5, FontFamily::Proportional),
        EXPRESION => FontId::new(13.5, FontFamily::Monospace),
        _ => FontId::new(12.5, FontFamily::Proportional),
    }
}

pub fn aplicar(ctx: &egui::Context) {
    // El sistema puede comunicar su tema después de inicializar la ventana.
    let mut v = if oscuro() {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = panel();
    v.window_fill = panel();
    v.extreme_bg_color = panel();
    v.faint_bg_color = panel_hundido();
    v.override_text_color = None;
    v.hyperlink_color = acento();
    v.selection.bg_fill = acento_suave();
    v.selection.stroke = Stroke::new(1.5, acento());
    v.window_stroke = Stroke::new(1.0, borde());
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(28),
    };
    v.popup_shadow = egui::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(24),
    };
    let radio = CornerRadius::same(6);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = radio;
    }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, texto());
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, separador());
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, texto());
    v.widgets.inactive.weak_bg_fill = panel_hundido();
    v.widgets.inactive.bg_fill = panel_hundido();
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, borde());
    v.widgets.hovered.weak_bg_fill = separador();
    v.widgets.hovered.bg_fill = separador();
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, borde_fuerte());
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, texto());
    v.widgets.active.fg_stroke = Stroke::new(1.5, texto());
    v.widgets.active.bg_fill = acento_suave();
    v.widgets.active.weak_bg_fill = acento_suave();
    v.widgets.active.bg_stroke = Stroke::new(1.5, acento());
    v.widgets.open.bg_fill = acento_suave();
    v.widgets.open.weak_bg_fill = acento_suave();
    v.widgets.open.bg_stroke = Stroke::new(1.0, acento());
    v.widgets.open.fg_stroke = Stroke::new(1.0, texto());
    v.widgets.hovered.expansion = 0.0;
    v.text_edit_bg_color = Some(panel());

    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(19.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(14.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(12.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(13.5, FontFamily::Monospace),
            ),
            (estilo(CIFRA), fuente(CIFRA)),
            (estilo(TITULO), fuente(TITULO)),
            (estilo(SECCION), fuente(SECCION)),
            (estilo(EXPRESION), fuente(EXPRESION)),
            (estilo(META), fuente(META)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.menu_margin = egui::Margin::same(8);
        s.interaction.tooltip_delay = 0.35;
        // Anillo de foco de teclado: visible y del color de acento.
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, borde_fuerte());
    });
}

/// Pinta el anillo de foco de teclado alrededor de `rect`.
pub fn anillo_foco(painter: &egui::Painter, rect: egui::Rect, radio: f32) {
    painter.rect_stroke(
        rect.expand(3.0),
        radio + 3.0,
        Stroke::new(2.0, foco()),
        egui::StrokeKind::Outside,
    );
}

/// Icono, color y fondo de cada estado. El texto lo aporta `EstadoPaso::clave`.
pub fn estado(e: &EstadoPaso) -> (Icono, Color32, Color32) {
    match e {
        EstadoPaso::Pendiente => (Icono::Reloj, texto_suave(), panel_hundido()),
        EstadoPaso::Ejecutando { .. } => (Icono::Giro, acento(), acento_suave()),
        EstadoPaso::Vigente(_) => (Icono::Visto, ok(), tinte(ok())),
        EstadoPaso::Obsoleto(_) => (Icono::Aviso, aviso(), aviso_fondo()),
        EstadoPaso::Cancelado => (Icono::Pausa, texto_suave(), panel_hundido()),
        EstadoPaso::Error(_) => (Icono::Cruz, error(), error_fondo()),
        EstadoPaso::Bloqueado { .. } => (Icono::Aviso, error(), error_fondo()),
        EstadoPaso::SinMotor => (Icono::Enchufe, error(), error_fondo()),
    }
}

/// Icono de una operación del catálogo por su id estable.
pub fn icono_operacion(id: &str) -> Icono {
    match id {
        "source" => Icono::Tabla,
        "derive" => Icono::Formula,
        "filter" => Icono::Embudo,
        "mean" => Icono::Media,
        "median" => Icono::Mediana,
        "quartiles" | "percentile" | "iqr" => Icono::Caja,
        "variance" | "standard_deviation" | "range" => Icono::Dispersion,
        "count_valid" | "count_missing" => Icono::Contar,
        _ => Icono::Resumen,
    }
}

pub fn color_operacion(id: &str, cat: c::Category) -> Color32 {
    match id {
        "select" | "assemble" => tono(Color32::from_rgb(0, 116, 132)),
        "long" => tono(Color32::from_rgb(162, 69, 105)),
        "sort" => tono(Color32::from_rgb(74, 90, 145)),
        "hypothesis" => tono(Color32::from_rgb(146, 55, 115)),
        "covariance" | "pearson" => tono(Color32::from_rgb(181, 83, 22)),
        _ => color_categoria(cat),
    }
}
