//! Render from model data, independent of screen zoom, theme and clipping.
use crate::{
    app::App,
    documento::{Operacion, Operando},
    textos::ingles,
};
use arboard::{Clipboard, ImageData};
use fontdue::Font;
use vs_contract::ModelReport;
type Ink = [u8; 3];
const DARK: Ink = [28, 49, 73];
const BLUE: Ink = [39, 89, 202];
const GRID: Ink = [215, 224, 234];
const W: usize = 1440;
const H: usize = 880;
struct Chart(Vec<u8>);
impl Chart {
    fn pixel(&mut self, x: i32, y: i32, ink: Ink, a: u8) {
        if !(0..W as i32).contains(&x) || !(0..H as i32).contains(&y) {
            return;
        }
        let offset = 4 * (y as usize * W + x as usize);
        for (c, v) in self.0[offset..offset + 3].iter_mut().zip(ink) {
            *c = ((v as u32 * a as u32 + *c as u32 * (255 - a as u32)) / 255) as u8;
        }
    }
    fn text(&mut self, x: i32, y: i32, size: f32, s: &str) {
        static FONT: std::sync::OnceLock<Font> = std::sync::OnceLock::new();
        let font = FONT.get_or_init(|| {
            Font::from_bytes(epaint_default_fonts::HACK_REGULAR, Default::default()).unwrap()
        });
        let mut left = x;
        for c in s.chars().take(90) {
            let (m, p) = font.rasterize(c, size);
            for (i, a) in p.into_iter().enumerate() {
                self.pixel(
                    left + m.xmin + (i % m.width) as i32,
                    y - m.ymin - m.height as i32 + (i / m.width) as i32,
                    DARK,
                    a,
                );
            }
            left += m.advance_width.round() as i32;
        }
    }
    fn dot(&mut self, (x, y): (i32, i32), r: i32, col: Ink) {
        for i in -r..=r {
            for j in -r..=r {
                if i * i + j * j <= r * r {
                    self.pixel(x + i, y + j, col, 255);
                }
            }
        }
    }
    fn line(&mut self, (x, y): (i32, i32), (u, v): (i32, i32), r: i32, col: Ink) {
        let n = (x - u).abs().max((y - v).abs()).max(1);
        for i in 0..=n {
            self.dot((x + (u - x) * i / n, y + (v - y) * i / n), r, col);
        }
    }
}
pub(crate) fn render(r: &ModelReport, title: &str, f: &crate::formato::Formato) -> Option<Vec<u8>> {
    let mut image = Chart(vec![255; W * H * 4]);
    let neural = r.network.is_some();
    let (dots, line) = if neural {
        (&[][..], r.history.as_slice())
    } else {
        (r.observations.as_slice(), r.curve.as_slice())
    };
    let bounds = |i: usize| {
        dots.iter()
            .chain(line)
            .map(|p| p[i])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(v), b.max(v))
            })
    };
    let (x0, x1) = bounds(0);
    let (y0, y1) = bounds(1);
    if !(x1 - x0).is_finite() || !(y1 - y0).is_finite() {
        return None;
    }
    let norm = |x: f64, a: f64, b: f64| if a == b { 0.5 } else { (x - a) / (b - a) };
    let pt = |p: &[f64; 2]| {
        (
            195 + (1100. * norm(p[0], x0, x1)).round() as i32,
            695 - (520. * norm(p[1], y0, y1)).round() as i32,
        )
    };
    image.text(56, 65, 33., &title.chars().take(64).collect::<String>());
    let legend = match (neural, r.multiple, ingles()) {
        (true, _, true) => "Training RMSE by epoch",
        (true, _, false) => "RMSE de entrenamiento por época",
        (_, true, true) => "X = predicted · Y = observed · Blue = perfect agreement",
        (_, true, false) => "X = predicción · Y = observación · Azul = ajuste perfecto",
        (_, false, true) => "Observed points · Predicted values in blue",
        _ => "Puntos observados · Predicción en azul",
    };
    image.text(56, 117, 25., legend);
    for i in 0..=5 {
        let y = 695 - 104 * i;
        image.line((195, y), (1295, y), 1, GRID);
        let num = |n: f64| {
            if n.abs() >= 1e5 || n != 0. && n.abs() < 0.001 {
                format!("{n:.2e}")
            } else {
                f.compacto(n)
            }
        };
        if y0 != y1 || i == 0 {
            image.text(23, y + 8, 20., &num(y0 + (y1 - y0) * i as f64 / 5.));
        }
        if x0 != x1 || i == 0 {
            image.text(
                155 + 220 * i,
                742,
                20.,
                &num(x0 + (x1 - x0) * i as f64 / 5.),
            );
        }
    }
    for p in dots {
        image.dot(pt(p), 6, DARK);
    }
    for pair in line.windows(2) {
        image.line(pt(&pair[0]), pt(&pair[1]), 3, BLUE);
    }
    let n = if neural { r.training } else { dots.len() };
    image.text(
        56,
        823,
        23.,
        &format!(
            "Tamiz   ·   {} {n}   ·   {} = {}",
            if neural {
                "n ="
            } else if ingles() {
                "First observations:"
            } else {
                "Primeras observaciones:"
            },
            if ingles() {
                "Validation RMSE"
            } else {
                "RMSE de validación"
            },
            f.compacto(r.rmse)
        ),
    );
    Some(image.0)
}
pub fn copiar(app: &mut App, r: &ModelReport, op: &Operacion) {
    let Operacion::Calcular {
        operador,
        columna,
        operando: Operando::Modelo { objetivo, .. },
        ..
    } = op
    else {
        return;
    };
    let title = format!(
        "{} · {}{}",
        crate::catalogo::nombre_aritmetica(*operador),
        objetivo,
        if r.multiple || r.network.is_some() {
            String::new()
        } else {
            format!(" ~ {columna}")
        }
    );
    let ok = render(r, &title, &app.formato).is_some_and(|pixels| {
        if app.clipboard.is_none() {
            app.clipboard = Clipboard::new().ok();
        }
        app.clipboard.as_mut().is_some_and(|c| {
            c.set_image(ImageData {
                width: W,
                height: H,
                bytes: pixels.into(),
            })
            .is_ok()
        })
    });
    app.notificar(match (ok, ingles()) {
        (true, true) => "Chart copied",
        (false, true) => "Could not copy chart",
        (true, false) => "Gráfico copiado",
        (false, false) => "No se pudo copiar el gráfico",
    });
}
