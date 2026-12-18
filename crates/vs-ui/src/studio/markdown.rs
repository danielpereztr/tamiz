use super::*;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
fn formula(ui: &mut Ui, tex: &str, inline: bool) {
    let id = egui::Id::unique(("tex", tex, inline, tema::oscuro()));
    let mut texture = ui.ctx().data_mut(|d| d.get_temp::<egui::TextureHandle>(id));
    if texture.is_none()
        && tex.len() < 512
        && tex.matches('{').count() < 32
        && !tex.contains("\\rule")
        && !tex.contains("\\kern")
    {
        let color = tema::texto();
        let options = latex_rust::PngOptions {
            display: !inline,
            dpi: latex_rust::Dim::from_i64(216),
            color: latex_rust::Color::rgb(color.r(), color.g(), color.b()),
            ..Default::default()
        };
        if let Ok(font) = latex_rust::MathFont::stix_two_math()
            && let Ok(ast) = latex_rust::parse(tex)
            && let Ok(tree) = latex_rust::layout(
                &ast,
                &font,
                if inline {
                    latex_rust::MathStyle::Text
                } else {
                    latex_rust::MathStyle::Display
                },
            )
            && tree.width.ceil_to_u32().is_ok_and(|w| w <= 100)
            && (&tree.height + &tree.depth)
                .ceil_to_u32()
                .is_ok_and(|h| h <= 16)
            && let Ok(bytes) = latex_rust::render_png(&tree, &font, &options)
            && let Ok(pm) = tiny_skia::Pixmap::decode_png(&bytes)
        {
            let img = egui::ColorImage::from_rgba_premultiplied(
                [pm.width() as usize, pm.height() as usize],
                pm.data(),
            );
            let t = ui.ctx().load_texture("formula", img, Default::default());
            ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
            texture = Some(t);
        }
    }
    if let Some(t) = texture {
        let size = t.resolution_vec2() * if inline { 0.44 } else { 0.53 };
        ui.add(
            egui::Image::new(&t).fit_to_exact_size(size * (ui.max_rect().width() / size.x).min(1.)),
        )
        .on_hover_text(tex);
    } else {
        ui.monospace(tex);
    }
}
pub(super) fn show(ui: &mut Ui, text: &str) {
    let md = text
        .replace("\\[", "$$")
        .replace("\\]", "$$")
        .replace("\\(", "$")
        .replace("\\)", "$")
        .replace("![", "[");
    let width = ui.available_width();
    let id = ui.next_auto_id();
    ui.push_id(id, |ui| {
        egui::ScrollArea::horizontal()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_max_width(width);
                let mut cache = CommonMarkCache::default();
                CommonMarkViewer::new()
                    .default_width(Some(width as usize))
                    .render_math_fn(Some(&formula))
                    .show(ui, &mut cache, &md);
            });
    });
}
