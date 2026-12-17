//! Selección de una hoja de Excel. Las coordenadas internas son absolutas y empiezan en cero.
use crate::{tema, textos::tr};
use calamine::{Data, Range, Reader, open_workbook_auto};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use std::{
    borrow::Cow,
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    time::Duration,
};

pub fn admite(path: &Path) -> bool {
    path.extension().and_then(|v| v.to_str()).is_some_and(|v| {
        matches!(
            v.to_ascii_lowercase().as_str(),
            "xlsx" | "xls" | "xlsm" | "xlsb"
        )
    })
}

const FILAS: u32 = 1_048_576;
const COLUMNAS: u32 = 16_384;
type Celda = (u32, u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rango {
    inicio: Celda,
    fin: Celda,
}
fn letra(mut n: u32) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            return s;
        }
        n = n / 26 - 1;
    }
}
fn referencia(s: &str) -> Option<Celda> {
    let s = s.trim().strip_prefix('$').unwrap_or(s.trim());
    let n = s.bytes().take_while(u8::is_ascii_alphabetic).count();
    if !(1..=3).contains(&n) {
        return None;
    }
    let col = s[..n].bytes().fold(0u32, |a, b| {
        a * 26 + u32::from(b.to_ascii_uppercase() - b'A' + 1)
    });
    let fila = s[n..].strip_prefix('$').unwrap_or(&s[n..]);
    if !fila.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let fila = fila.parse::<u32>().ok()?;
    if !(1..=FILAS).contains(&fila) || col > COLUMNAS {
        return None;
    }
    Some((fila - 1, col - 1))
}
impl Rango {
    fn entre(a: Celda, b: Celda) -> Self {
        Self {
            inicio: (a.0.min(b.0), a.1.min(b.1)),
            fin: (a.0.max(b.0), a.1.max(b.1)),
        }
    }
    fn leer(s: &str) -> Option<Self> {
        let (a, b) = s.split_once(':').unwrap_or((s, s));
        Some(Self::entre(referencia(a)?, referencia(b)?))
    }
    fn texto(self) -> String {
        let nombre = |(f, c)| format!("{}{}", letra(c), f + 1);
        if self.inicio == self.fin {
            nombre(self.inicio)
        } else {
            format!("{}:{}", nombre(self.inicio), nombre(self.fin))
        }
    }
    fn ancho(self) -> u32 {
        self.fin.1 - self.inicio.1 + 1
    }
    fn alto(self) -> u32 {
        self.fin.0 - self.inicio.0 + 1
    }
    fn validar(self, datos: Option<Self>, cabecera: bool) -> Result<(), &'static str> {
        let Some(d) = datos else {
            return Err("Esta hoja está vacía.");
        };
        if self.alto() <= u32::from(cabecera) {
            return Err("Incluye alguna fila de datos o desmarca los encabezados.");
        }
        if self.ancho() > 1024 || self.alto().saturating_mul(self.ancho()) > 20_000_000 {
            return Err(
                "Reduce la selección a 1.024 columnas y 20 millones de celdas como máximo.",
            );
        }
        if self.inicio.0 + u32::from(cabecera) > d.fin.0
            || self.inicio.1 > d.fin.1
            || self.fin.0 < d.inicio.0
            || self.fin.1 < d.inicio.1
        {
            return Err("El rango no contiene datos.");
        }
        Ok(())
    }
}
fn valor(hoja: &Range<Data>, pos: Celda) -> Cow<'_, str> {
    match hoja.get_value(pos) {
        None | Some(Data::Empty) => Cow::Borrowed(""),
        Some(Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s)) => Cow::Borrowed(s),
        Some(Data::DateTime(d)) if d.is_datetime() => {
            let (y, m, d, h, min, s, ms) = d.to_ymd_hms_milli();
            let mut fecha = format!("{y:04}-{m:02}-{d:02}");
            if (h, min, s, ms) != (0, 0, 0, 0) {
                fecha.push_str(&format!(" {h:02}:{min:02}:{s:02}"));
                if ms != 0 {
                    fecha.push_str(&format!(".{ms:03}"));
                }
            }
            Cow::Owned(fecha)
        }
        Some(d) => Cow::Owned(d.to_string()),
    }
}
fn valor_visible(hoja: &Range<Data>, pos: Celda, coma: bool) -> Cow<'_, str> {
    let v = valor(hoja, pos);
    if coma && matches!(hoja.get_value(pos), Some(Data::Float(_))) && v.contains('.') {
        return Cow::Owned(v.replace('.', ","));
    }
    v
}

fn nombres(hoja: &Range<Data>, r: Rango, cabecera: bool) -> (Vec<String>, bool) {
    let mut usados = HashSet::new();
    let mut reparados = false;
    let nombres = (r.inicio.1..=r.fin.1)
        .map(|c| {
            let v = if cabecera {
                valor(hoja, (r.inicio.0, c)).trim().to_owned()
            } else {
                letra(c)
            };
            let base = if v.is_empty() {
                reparados = true;
                letra(c)
            } else {
                v
            };
            let mut nombre = base.clone();
            let mut i = 2;
            while !usados.insert(nombre.clone()) {
                reparados = true;
                nombre = format!("{base}_{i}");
                i += 1;
            }
            nombre
        })
        .collect();
    (nombres, reparados)
}
fn preparar(
    hoja: &Range<Data>,
    r: Rango,
    cabecera: bool,
    coma: bool,
) -> Result<Vec<u8>, &'static str> {
    let error = "No se ha podido preparar la selección.";
    r.validar(ocupado(hoja), cabecera)?;
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(nombres(hoja, r, cabecera).0)
        .map_err(|_| error)?;
    let mut datos = false;
    for f in r.inicio.0 + u32::from(cabecera)..=r.fin.0 {
        for c in r.inicio.1..=r.fin.1 {
            let v = valor(hoja, (f, c));
            // Excel guarda algunos decimales como texto. El motor lee punto decimal.
            let v = if coma
                && v.contains(',')
                && matches!(hoja.get_value((f, c)), Some(Data::String(_)))
            {
                let n = v.trim().replace(',', ".");
                if n.parse::<f64>().is_ok_and(f64::is_finite) {
                    Cow::Owned(n)
                } else {
                    v
                }
            } else {
                v
            };
            datos |= !v.is_empty();
            w.write_field(v.as_bytes()).map_err(|_| error)?;
        }
        w.write_record(None::<&[u8]>).map_err(|_| error)?;
        if w.get_ref().len() > 256 * 1024 * 1024 {
            return Err("La selección supera 256 MB. Elige un rango más pequeño.");
        }
    }
    if !datos {
        return Err("El rango no contiene datos.");
    }
    w.into_inner().map_err(|_| error)
}
fn ocupado(h: &Range<Data>) -> Option<Rango> {
    Some(Rango {
        inicio: h.start()?,
        fin: h.end()?,
    })
}

enum Pedido {
    Hoja(usize),
    Preparar(Rango, bool, bool),
}
enum Respuesta {
    Libro(Vec<String>),
    Hoja(Arc<Range<Data>>),
    Datos(Vec<u8>),
    Error(&'static str),
}
fn leer_libro(path: PathBuf, rx: Receiver<Pedido>, tx: Sender<Respuesta>) {
    let Ok(mut libro) = open_workbook_auto(path) else {
        let _=tx.send(Respuesta::Error("No se pudo abrir el libro. Comprueba el formato y que no esté protegido con contraseña."));
        return;
    };
    let hojas = libro.sheet_names();
    if hojas.is_empty() {
        let _ = tx.send(Respuesta::Error("El libro no contiene hojas."));
        return;
    }
    if tx.send(Respuesta::Libro(hojas.clone())).is_err() {
        return;
    }
    let mut actual = None;
    while let Ok(pedido) = rx.recv() {
        let respuesta = match pedido {
            Pedido::Hoja(i) => {
                actual = None;
                match libro.worksheet_range(&hojas[i]) {
                    Ok(h) => {
                        let hoja = Arc::new(h);
                        actual = Some(hoja.clone());
                        Respuesta::Hoja(hoja)
                    }
                    Err(_) => Respuesta::Error("No se pudo leer esta hoja. Prueba con otra."),
                }
            }
            Pedido::Preparar(r, cabecera, coma) => {
                let Some(h) = &actual else { break };
                match preparar(h, r, cabecera, coma) {
                    Ok(csv) => Respuesta::Datos(csv),
                    Err(e) => Respuesta::Error(e),
                }
            }
        };
        if tx.send(respuesta).is_err() {
            break;
        }
    }
}
pub enum Accion {
    Esperar,
    Cerrar,
    Importar(PathBuf, Vec<u8>, bool),
}
pub struct Excel {
    ruta: PathBuf,
    con_datos: bool,
    agregar: bool,
    tx: Sender<Pedido>,
    rx: Receiver<Respuesta>,
    hojas: Vec<String>,
    indice: usize,
    hoja: Option<Arc<Range<Data>>>,
    campo: String,
    cabecera: bool,
    activa: Option<Celda>,
    coma: bool,
    ancla: Option<Celda>,
    enfocar: bool,
    pendiente: bool,
    error: Option<&'static str>,
}
impl Excel {
    pub fn abrir(ruta: PathBuf, con_datos: bool) -> Self {
        let (tx, pedidos) = mpsc::channel();
        let (respuestas, rx) = mpsc::channel();
        let path = ruta.clone();
        std::thread::spawn(move || leer_libro(path, pedidos, respuestas));
        let _ = tx.send(Pedido::Hoja(0));
        Self {
            ruta,
            con_datos,
            agregar: false,
            tx,
            rx,
            hojas: vec![],
            indice: 0,
            hoja: None,
            campo: String::new(),
            cabecera: true,
            activa: None,
            coma: !crate::textos::ingles(),
            ancla: None,
            enfocar: false,
            pendiente: true,
            error: None,
        }
    }
    fn pedir(&mut self, p: Pedido) {
        self.error = None;
        self.pendiente = true;
        let _ = self.tx.send(p);
    }
    fn seleccionar(&mut self, r: Rango) {
        self.campo = r.texto();
        self.enfocar = true;
        self.error = None;
    }
    pub fn mostrar(&mut self, ctx: &egui::Context) -> Accion {
        if self.pendiente {
            match self.rx.try_recv() {
                Ok(Respuesta::Libro(lista)) => self.hojas = lista,
                Ok(Respuesta::Hoja(h)) => {
                    self.pendiente = false;
                    if let Some(r) = ocupado(&h) {
                        self.seleccionar(r);
                        self.cabecera = r.alto() > 1;
                    }
                    self.activa = None;
                    self.hoja = Some(h);
                }
                Ok(Respuesta::Datos(csv)) => {
                    return Accion::Importar(self.ruta.clone(), csv, self.agregar);
                }
                Ok(Respuesta::Error(e)) => {
                    self.error = Some(e);
                    self.pendiente = false;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("No se ha podido preparar la selección.");
                    self.pendiente = false;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
            ctx.request_repaint_after(Duration::from_millis(32));
        }
        let mut cerrar = false;
        let modal = egui::Modal::new(egui::Id::unique("excel")).show(ctx, |ui| {
            let size = ctx.content_rect().size() - vec2(54., 60.);
            ui.set_width(size.x.min(1520.));
            ui.horizontal(|ui| {
                ui.heading(tr("Importar Excel"));
                ui.add(
                    egui::Label::new(tema::meta(
                        self.ruta.file_name().unwrap_or_default().to_string_lossy(),
                    ))
                    .truncate(),
                );
            });
            ui.separator();
            let alto = size.y.min(890.) - 48.;
            if size.x < 675. {
                egui::ScrollArea::vertical()
                    .max_height(alto)
                    .show(ui, |ui| {
                        self.opciones(ui, &mut cerrar);
                        self.tabla(ui, (alto - 190.).max(200.));
                    });
            } else {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(252., alto),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(252.);
                            egui::ScrollArea::vertical()
                                .max_height(alto)
                                .show(ui, |ui| self.opciones(ui, &mut cerrar));
                        },
                    );
                    self.tabla(ui, alto);
                });
            }
        });
        if cerrar || modal.should_close() {
            Accion::Cerrar
        } else {
            Accion::Esperar
        }
    }
    fn opciones(&mut self, ui: &mut Ui, cerrar: &mut bool) {
        ui.spacing_mut().item_spacing.y = 9.;
        if !self.hojas.is_empty() {
            ui.label(tema::seccion(tr("Hoja")));
            let previo = self.indice;
            ui.add_enabled_ui(!self.pendiente, |ui| {
                egui::ComboBox::from_id_salt("hoja_excel")
                    .width(ui.available_width())
                    .selected_text(&self.hojas[self.indice])
                    .show_ui(ui, |ui| {
                        for (i, nombre) in self.hojas.iter().enumerate() {
                            ui.selectable_value(&mut self.indice, i, nombre);
                        }
                    })
                    .response
                    .widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr("Hoja"))
                    });
            });
            if previo != self.indice {
                self.hoja = None;
                self.campo.clear();
                self.ancla = None;
                self.pedir(Pedido::Hoja(self.indice));
            }
        }
        if let Some(h) = self.hoja.clone() {
            let usado = ocupado(&h);
            ui.label(tema::seccion(tr("Rango de celdas")));
            let campo = ui.add(
                egui::TextEdit::singleline(&mut self.campo)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .hint_text("B2:Q55"),
            );
            campo.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, tr("Rango de celdas"))
            });
            ui.label(tema::meta(tr(
                "Arrastra sobre las celdas o escribe un rango.",
            )));
            if campo.lost_focus()
                && let Some(r) = Rango::leer(&self.campo)
            {
                self.campo = r.texto();
            }
            if campo.changed() {
                self.enfocar = true;
                self.error = None;
            }
            if let Some(r) = usado
                && ui.link(tr("Seleccionar todos los datos")).clicked()
            {
                self.seleccionar(r)
            }
            if ui
                .checkbox(
                    &mut self.cabecera,
                    tr("Primera fila como nombres de columna"),
                )
                .changed()
            {
                self.error = None
            }
            ui.label(tema::seccion(tr("Separador decimal")));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.coma, true, tr("Coma (1,25)"));
                ui.selectable_value(&mut self.coma, false, tr("Punto (1.25)"));
            });
            ui.separator();
            let seleccion = Rango::leer(&self.campo)
                .ok_or("Escribe un rango válido, por ejemplo B2:Q55.")
                .and_then(|r| {
                    r.validar(usado, self.cabecera)?;
                    Ok(r)
                });
            if let Ok(r) = seleccion {
                let filas = r.alto() - u32::from(self.cabecera);
                let cols = r.ancho();
                ui.strong(if crate::textos::ingles() {
                    format!("{filas} data rows · {cols} columns")
                } else {
                    format!("{filas} filas de datos · {cols} columnas")
                });
                let (nombres, reparados) = nombres(&h, r, self.cabecera);
                if reparados {
                    ui.label(tema::meta(tr(
                        "Los nombres vacíos o repetidos se completarán automáticamente.",
                    )));
                }
                ui.add(egui::Label::new(tema::meta(nombres.join("  ·  "))).truncate());
            } else if usado.is_none() {
                ui.label(tr("Esta hoja está vacía."));
            } else if let Err(e) = seleccion {
                ui.colored_label(tema::error(), tr(e));
            }
            ui.add_space(6.);
            let principal = if self.con_datos {
                tr("Añadir como otra tabla")
            } else {
                tr("Importar selección")
            };
            ui.add_enabled_ui(seleccion.is_ok() && !self.pendiente, |ui| {
                let agregar = ui
                    .add(
                        egui::Button::new(RichText::new(principal).color(crate::tema::panel()))
                            .fill(tema::acento())
                            .min_size(vec2(ui.available_width(), 36.)),
                    )
                    .clicked();
                let sustituir =
                    self.con_datos && ui.button(tr("Sustituir la tabla actual")).clicked();
                if (agregar || sustituir)
                    && let Ok(r) = seleccion
                {
                    self.agregar = self.con_datos && agregar;
                    self.pedir(Pedido::Preparar(r, self.cabecera, self.coma));
                }
            });
        }
        if let Some(e) = self.error {
            ui.colored_label(tema::error(), tr(e));
        }
        if ui.button(crate::textos::t("accion.cancelar")).clicked() {
            *cerrar = true;
        }
    }
    fn tabla(&mut self, ui: &mut Ui, alto: f32) {
        let size = vec2(ui.available_width(), alto);
        ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(size.x);
            if self.pendiente || self.hoja.is_none() {
                ui.set_min_height(alto);
                if self.pendiente {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Leyendo Excel…"));
                    });
                }
                return;
            }
            let hoja = self.hoja.clone().unwrap();
            let rango = Rango::leer(&self.campo);
            let inicio = ui.cursor().top();
            ui.horizontal(|ui| {
                ui.set_height(H);
                if let Some((f, c)) = self.activa {
                    ui.strong(format!("{}{}", letra(c), f + 1));
                    ui.separator();
                    egui::ScrollArea::horizontal()
                        .id_salt(("valor", f, c))
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(valor_visible(&hoja, (f, c), self.coma))
                                        .monospace(),
                                )
                                .extend()
                                .selectable(true),
                            );
                        });
                } else {
                    ui.label(tema::meta(tr(
                        "Pulsa una celda para ver su valor completo.",
                    )));
                }
            });
            let alto = (alto - (ui.cursor().top() - inicio)).max(H);

            let mut area = egui::ScrollArea::both()
                .id_salt(("excel", self.indice))
                .max_height(alto)
                .auto_shrink([false, false]);
            if self.enfocar
                && let Some(r) = rango
            {
                self.enfocar = false;
                area = area.scroll_offset(vec2(
                    r.inicio.1.saturating_sub(1) as f32 * W,
                    r.inicio.0.saturating_sub(1) as f32 * H,
                ));
            }
            area.show_viewport(ui, |ui, vista| {
                let mut fin = hoja.end().unwrap_or_default();
                if let Some(r) = rango {
                    fin.0 = fin.0.max(r.fin.0);
                    fin.1 = fin.1.max(r.fin.1);
                }
                let nf = (fin.0 + 6).clamp(60, FILAS);
                let nc = (fin.1 + 3).clamp(20, COLUMNAS);
                let tam = vec2(INDICE + W * nc as f32, H * (nf + 1) as f32).max(vista.size());
                let (rect, res) = ui.allocate_exact_size(tam, Sense::click_and_drag());
                res.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Label, true, tr("Vista previa de Excel"))
                });
                let visible = vista.translate(rect.min.to_vec2());
                let origen = rect.min + vec2(INDICE, H);
                let datos = Rect::from_min_max(visible.min + vec2(INDICE, H), visible.max);
                let pos =
                    |p: egui::Pos2| (((p.y - origen.y) / H) as u32, ((p.x - origen.x) / W) as u32);
                if let Some(p) = res.interact_pointer_pos() {
                    let inicio = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
                    if (res.clicked() || res.drag_started()) && datos.contains(inicio) {
                        let a = pos(inicio);
                        if a.0 < nf && a.1 < nc {
                            self.activa = Some(a);
                            self.ancla = res.drag_started().then_some(a);
                        }
                    }
                    if let Some(a) = self.ancla
                        && pos(datos.clamp(p)) != a
                    {
                        let b = pos(datos.clamp(p));
                        self.campo = Rango::entre(a, (b.0.min(nf - 1), b.1.min(nc - 1))).texto();
                        self.error = None;
                        if res.dragged() && !datos.contains(p) {
                            ui.scroll_with_delta(
                                (datos.clamp(p) - p).clamp(vec2(-32., -32.), vec2(32., 32.)),
                            );
                        }
                    }
                }
                if !ui.input(|i| i.pointer.primary_down()) {
                    self.ancla = None;
                }
                if let Some(p) = res.hover_pos()
                    && datos.contains(p)
                    && self.ancla.is_none()
                {
                    let v = valor_visible(&hoja, pos(p), self.coma);
                    if v.chars().count() > 13 {
                        res.on_hover_text(v.chars().take(500).collect::<String>());
                    }
                }
                let sel = Rango::leer(&self.campo);
                let (f, c) = pos(datos.min);
                let (ff, cc) = pos(datos.max);
                let painter = ui.painter().with_clip_rect(visible);
                painter.rect_filled(visible, 0., tema::panel());
                let celda = |fila: u32, col: u32| {
                    Rect::from_min_size(origen + vec2(col as f32 * W, fila as f32 * H), vec2(W, H))
                };
                for fila in f..=ff.min(nf - 1) {
                    for col in c..=cc.min(nc - 1) {
                        let r = celda(fila, col);
                        let dentro = sel.is_some_and(|s| {
                            fila >= s.inicio.0
                                && fila <= s.fin.0
                                && col >= s.inicio.1
                                && col <= s.fin.1
                        });
                        let titulo =
                            dentro && self.cabecera && sel.is_some_and(|s| s.inicio.0 == fila);
                        let v = valor_visible(&hoja, (fila, col), self.coma);
                        pintar(
                            &painter,
                            r,
                            &v,
                            if titulo {
                                tema::acento()
                            } else if dentro {
                                tema::acento_suave()
                            } else {
                                tema::panel()
                            },
                            if titulo {
                                crate::tema::panel()
                            } else {
                                tema::texto()
                            },
                            Align2::LEFT_CENTER,
                        );
                        if self.activa == Some((fila, col)) {
                            painter.rect_stroke(
                                r,
                                0.,
                                Stroke::new(2., tema::acento()),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                }
                if let Some(s) = sel {
                    let r = Rect::from_min_max(
                        celda(s.inicio.0, s.inicio.1).min,
                        celda(s.fin.0, s.fin.1).max,
                    );
                    painter.rect_stroke(
                        r,
                        0.,
                        Stroke::new(2., tema::acento()),
                        egui::StrokeKind::Inside,
                    );
                }
                for col in c..=cc.min(nc - 1) {
                    let r =
                        Rect::from_min_size(pos2(celda(0, col).left(), visible.top()), vec2(W, H));
                    pintar(
                        &painter,
                        r,
                        &letra(col),
                        tema::lienzo(),
                        tema::texto_suave(),
                        Align2::CENTER_CENTER,
                    );
                }
                for fila in f..=ff.min(nf - 1) {
                    let r = Rect::from_min_size(
                        pos2(visible.left(), celda(fila, 0).top()),
                        vec2(INDICE, H),
                    );
                    pintar(
                        &painter,
                        r,
                        &(fila + 1).to_string(),
                        tema::lienzo(),
                        tema::texto_suave(),
                        Align2::CENTER_CENTER,
                    );
                }
                pintar(
                    &painter,
                    Rect::from_min_size(visible.min, vec2(INDICE, H)),
                    "",
                    tema::lienzo(),
                    tema::texto_suave(),
                    Align2::CENTER_CENTER,
                );
            });
        });
    }
}
const W: f32 = 116.;
const H: f32 = 27.;
const INDICE: f32 = 64.;
fn pintar(p: &egui::Painter, r: Rect, v: &str, bg: Color32, color: Color32, a: Align2) {
    p.rect_filled(r, 0., bg);
    p.rect_stroke(
        r,
        0.,
        Stroke::new(0.7, tema::borde()),
        egui::StrokeKind::Inside,
    );
    if !v.is_empty() {
        let interior = r.shrink2(vec2(6., 1.));
        p.with_clip_rect(interior).text(
            a.pos_in_rect(&interior),
            a,
            v.chars().take(80).collect::<String>(),
            FontId::proportional(13.),
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rangos() {
        assert_eq!(Rango::leer(" $q$55: B2 ").unwrap().texto(), "B2:Q55");
        for c in 0..COLUMNAS {
            assert_eq!(referencia(&format!("{}19", letra(c))), Some((18, c)));
        }
        for s in [
            "Q0", "A-1", "4A", "A1:B2:C3", "XFE1", "A1048577", "A1:", "1", "á8",
        ] {
            assert!(Rango::leer(s).is_none(), "{s}");
        }
    }
    #[test]
    fn decimales_excel() {
        let mut h = Range::new((0, 0), (0, 1));
        h.set_value((0, 0), Data::Float(-5.328415135506875));
        h.set_value((0, 1), Data::String("1,25".into()));
        let r = ocupado(&h).unwrap();
        assert_eq!(valor_visible(&h, (0, 0), true), "-5,328415135506875");
        assert_eq!(valor_visible(&h, (0, 0), false), "-5.328415135506875");
        assert_eq!(
            preparar(&h, r, false, true).unwrap(),
            b"A,B\n-5.328415135506875,1.25\n"
        );
        assert_eq!(
            preparar(&h, r, false, false).unwrap(),
            b"A,B\n-5.328415135506875,\"1,25\"\n"
        );
    }
    #[test]
    fn cabeceras_y_vacios() {
        let mut h = Range::new((1, 1), (3, 3));
        h.set_value((1, 1), Data::String("a".into()));
        h.set_value((1, 3), Data::String("a".into()));
        h.set_value((2, 1), Data::String("Madrid, España".into()));
        h.set_value((3, 3), Data::Float(1.5));
        let r = ocupado(&h).unwrap();
        assert_eq!(
            String::from_utf8(preparar(&h, r, true, true).unwrap()).unwrap(),
            "a,C,a_2\n\"Madrid, España\",,\n,,1.5\n"
        );
        assert!(preparar(&h, Rango::leer("B2:D2").unwrap(), true, true).is_err());
    }
}
