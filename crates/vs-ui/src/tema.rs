//! Sistema visual: superficies claras, un único acento azul para selección y
//! acción principal, foco de teclado bien visible y una jerarquía tipográfica
//! reutilizable (cifra, título, sección, expresión y metadatos).
//!
//! Contraste: todo texto usa `TEXTO` o `TEXTO_SUAVE` sobre superficies claras
//! (≥ 4,5:1). Los colores de categoría solo tiñen iconos y bordes; nunca son
//! la única señal (siempre acompañan un nombre).

use crate::iconos::Icono;
use crate::sesion::EstadoPaso;
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, RichText, Stroke, TextStyle, Visuals,
};
use vs_contract as c;

// ── Superficies ─────────────────────────────────────────────────────────
pub const FONDO: Color32 = Color32::from_rgb(0xF4, 0xF6, 0xF9);
pub const PANEL: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const PANEL_HUNDIDO: Color32 = Color32::from_rgb(0xF7, 0xF8, 0xFA);
pub const LIENZO: Color32 = Color32::from_rgb(0xEE, 0xF1, 0xF5);
pub const REJILLA: Color32 = Color32::from_rgb(0xD5, 0xDA, 0xE1);
pub const BORDE: Color32 = Color32::from_rgb(0xD9, 0xDE, 0xE5);
pub const BORDE_FUERTE: Color32 = Color32::from_rgb(0xB8, 0xC0, 0xCB);
pub const SEPARADOR: Color32 = Color32::from_rgb(0xE8, 0xEB, 0xF0);

// ── Texto ───────────────────────────────────────────────────────────────
pub const TEXTO: Color32 = Color32::from_rgb(0x16, 0x20, 0x2B);
pub const TEXTO_SUAVE: Color32 = Color32::from_rgb(0x52, 0x5E, 0x6D);
/// Solo para trazos decorativos, nunca para texto.
pub const TENUE: Color32 = Color32::from_rgb(0x9A, 0xA4, 0xB1);

// ── Acento (selección, foco y acción principal) ─────────────────────────
pub const ACENTO: Color32 = Color32::from_rgb(0x24, 0x57, 0xD6);
pub const ACENTO_HOVER: Color32 = Color32::from_rgb(0x1D, 0x4B, 0xBF);
pub const ACENTO_OSCURO: Color32 = Color32::from_rgb(0x17, 0x3D, 0x9E);
pub const ACENTO_SUAVE: Color32 = Color32::from_rgb(0xE8, 0xEE, 0xFC);
pub const ACENTO_MEDIO: Color32 = Color32::from_rgb(0x9D, 0xB5, 0xF0);
pub const FOCO: Color32 = Color32::from_rgb(0x24, 0x57, 0xD6);
pub const DESHABILITADO: Color32 = Color32::from_rgb(0xA9, 0xB3, 0xC2);

// ── Estados (solo cuando hay algo que contar) ───────────────────────────
pub const OK: Color32 = Color32::from_rgb(0x1A, 0x7F, 0x37);
pub const AVISO: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x00);
pub const AVISO_FONDO: Color32 = Color32::from_rgb(0xFF, 0xF5, 0xDB);
pub const ERROR: Color32 = Color32::from_rgb(0xC4, 0x1E, 0x2A);
pub const ERROR_FONDO: Color32 = Color32::from_rgb(0xFD, 0xEC, 0xEE);
/// Fondo de celdas y términos resaltados en explicaciones.
pub const RESALTE: Color32 = Color32::from_rgb(0xFF, 0xF0, 0xB3);
/// Fondo de columnas que usa el paso seleccionado.
pub const COLUMNA_USADA: Color32 = Color32::from_rgb(0xEE, 0xF3, 0xFE);

// ── Categorías del catálogo ─────────────────────────────────────────────
pub const CAT_DATOS: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);
pub const CAT_TRANSFORMAR: Color32 = Color32::from_rgb(0x5B, 0x45, 0xC8);
pub const CAT_FILTRAR: Color32 = Color32::from_rgb(0x0E, 0x6E, 0x66);
pub const CAT_RESUMIR: Color32 = Color32::from_rgb(0xA1, 0x4A, 0x0B);

pub fn color_categoria(categoria: c::Category) -> Color32 {
    match categoria {
        c::Category::Data => CAT_DATOS,
        c::Category::Transform => CAT_TRANSFORMAR,
        c::Category::Filter => CAT_FILTRAR,
        c::Category::Summary => CAT_RESUMIR,
    }
}

/// Fondo muy suave del color de categoría (para el cuadro del icono).
pub fn tinte(color: Color32) -> Color32 {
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
    RichText::new(texto).text_style(estilo(CIFRA)).color(TEXTO)
}

/// Título de panel, tarjeta o ficha.
pub fn titulo(texto: impl Into<String>) -> RichText {
    RichText::new(texto).text_style(estilo(TITULO)).color(TEXTO)
}

/// Rótulo de sección en versalitas.
pub fn seccion(texto: &str) -> RichText {
    RichText::new(texto.to_uppercase())
        .text_style(estilo(SECCION))
        .color(TEXTO_SUAVE)
}

/// Expresión o fórmula en monoespaciada.
pub fn expresion(texto: impl Into<String>) -> RichText {
    RichText::new(texto)
        .text_style(estilo(EXPRESION))
        .color(TEXTO)
}

/// Metadatos: recuentos, procedencia, notas.
pub fn meta(texto: impl Into<String>) -> RichText {
    RichText::new(texto)
        .text_style(estilo(META))
        .color(TEXTO_SUAVE)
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
    let mut v = Visuals::light();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::WHITE;
    v.faint_bg_color = PANEL_HUNDIDO;
    v.override_text_color = None;
    v.hyperlink_color = ACENTO;
    v.selection.bg_fill = ACENTO_SUAVE;
    v.selection.stroke = Stroke::new(1.5, ACENTO);
    v.window_stroke = Stroke::new(1.0, BORDE);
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
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXTO);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, SEPARADOR);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXTO);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0xF2, 0xF4, 0xF7);
    v.widgets.inactive.bg_fill = Color32::from_rgb(0xF2, 0xF4, 0xF7);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDE);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xE8, 0xEC, 0xF2);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0xE8, 0xEC, 0xF2);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDE_FUERTE);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXTO);
    v.widgets.active.fg_stroke = Stroke::new(1.5, TEXTO);
    v.widgets.active.bg_fill = ACENTO_SUAVE;
    v.widgets.active.weak_bg_fill = ACENTO_SUAVE;
    v.widgets.active.bg_stroke = Stroke::new(1.5, ACENTO);
    v.widgets.open.bg_fill = ACENTO_SUAVE;
    v.widgets.open.weak_bg_fill = ACENTO_SUAVE;
    v.widgets.open.bg_stroke = Stroke::new(1.0, ACENTO);
    v.widgets.open.fg_stroke = Stroke::new(1.0, TEXTO);
    v.widgets.hovered.expansion = 0.0;
    v.text_edit_bg_color = Some(Color32::WHITE);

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
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDE_FUERTE);
    });
}

/// Pinta el anillo de foco de teclado alrededor de `rect`.
pub fn anillo_foco(painter: &egui::Painter, rect: egui::Rect, radio: f32) {
    painter.rect_stroke(
        rect.expand(3.0),
        radio + 3.0,
        Stroke::new(2.0, FOCO),
        egui::StrokeKind::Outside,
    );
}

/// Icono, color y fondo de cada estado. El texto lo aporta `EstadoPaso::clave`.
pub fn estado(e: &EstadoPaso) -> (Icono, Color32, Color32) {
    match e {
        EstadoPaso::Pendiente => (Icono::Reloj, TEXTO_SUAVE, PANEL_HUNDIDO),
        EstadoPaso::Ejecutando { .. } => (Icono::Giro, ACENTO, ACENTO_SUAVE),
        EstadoPaso::Vigente(_) => (Icono::Visto, OK, Color32::from_rgb(0xE6, 0xF4, 0xEA)),
        EstadoPaso::Obsoleto(_) => (Icono::Aviso, AVISO, AVISO_FONDO),
        EstadoPaso::Cancelado => (Icono::Pausa, TEXTO_SUAVE, PANEL_HUNDIDO),
        EstadoPaso::Error(_) => (Icono::Cruz, ERROR, ERROR_FONDO),
        EstadoPaso::Bloqueado { .. } => (Icono::Aviso, ERROR, ERROR_FONDO),
        EstadoPaso::SinMotor => (Icono::Enchufe, ERROR, ERROR_FONDO),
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
        "select" | "assemble" => Color32::from_rgb(0, 116, 132),
        "long" => Color32::from_rgb(162, 69, 105),
        "sort" => Color32::from_rgb(74, 90, 145),
        "hypothesis" => Color32::from_rgb(146, 55, 115),
        "covariance" | "pearson" => Color32::from_rgb(181, 83, 22),
        _ => color_categoria(cat),
    }
}
