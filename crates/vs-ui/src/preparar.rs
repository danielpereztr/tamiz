use crate::{app::App, documento::Dataset, sesion::Importacion};
use eframe::egui;
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
};
use vs_contract::{self as c, ColumnType::Category, Preparation};

pub fn tr(es: &'static str, en: &'static str) -> &'static str {
    if crate::textos::ingles() { en } else { es }
}
#[derive(Default)]
pub struct Panel {
    pub queue: VecDeque<PathBuf>,
    pub pending: Option<PathBuf>,
    pub dialog: Option<Dialog>,
}
pub enum Dialog {
    Join {
        right: usize,
        a: usize,
        b: usize,
        inner: bool,
        expand: bool,
    },
    Clean {
        col: usize,
        comma: bool,
        missing: bool,
        invalid: Vec<usize>,
        draft: BTreeMap<usize, String>,
    },
}
impl App {
    pub(crate) fn abrir_varios(&mut self, mut files: Vec<PathBuf>, add: bool) {
        if files.is_empty() {
            return;
        }
        if self.prep.pending.is_some() || self.prep.dialog.is_some() || self.excel.is_some() {
            self.notificar(tr(
                "Termina la importación actual.",
                "Finish the current import.",
            ));
            return;
        }
        if files.len() == 1 && !add {
            self.abrir_archivo(files.remove(0));
            return;
        }
        if files.iter().any(|p| {
            !crate::excel::admite(p)
                && !p.extension().is_some_and(|s| s.eq_ignore_ascii_case("csv"))
        }) {
            self.notificar(tr(
                "Selecciona solo archivos CSV o Excel. Abre los proyectos por separado.",
                "Select CSV or Excel files only. Open projects separately.",
            ));
            return;
        }
        self.sesion.descartar_importacion();
        self.prep.queue.extend(files);
        self.lateral = crate::app::Lateral::Datos;
        self.ver_datos = Some(true);
    }
}
fn id(d: &Dataset) -> usize {
    d.columnas
        .iter()
        .position(|v| v.nombre.eq_ignore_ascii_case("id"))
        .unwrap_or(0)
}
fn same(d: &Dataset, key: &str) -> usize {
    d.columnas
        .iter()
        .position(|v| v.nombre.eq_ignore_ascii_case(key))
        .unwrap_or_else(|| id(d))
}
fn clean(d: &Dataset, col: usize, comma: bool) -> Dialog {
    let Category(labels) = &d.columnas[col].tipo else {
        unreachable!()
    };
    let invalid = labels
        .iter()
        .enumerate()
        .filter_map(|(i, s)| c::parse_decimal(s, comma).is_none().then_some(i))
        .collect();
    Dialog::Clean {
        col,
        comma,
        invalid,
        draft: Default::default(),
        missing: false,
    }
}
pub fn acciones(app: &mut App, ui: &mut egui::Ui, d: &Dataset) {
    if let Some(pick) = app.selector_varios.as_mut()
        && ui.button(tr("Añadir tablas…", "Add tables…")).clicked()
    {
        let files = pick();
        app.abrir_varios(files, true);
    }
    if let Some((right, r)) = app
        .otros
        .iter()
        .enumerate()
        .find_map(|(i, v)| Some((i, v.doc.dataset.as_ref()?)))
        && ui.button(tr("Cruzar tablas", "Join tables")).clicked()
    {
        let a = id(d);
        let b = same(r, &d.columnas[a].nombre);
        app.sesion.descartar_importacion();
        app.prep.dialog = Some(Dialog::Join {
            right,
            a,
            b,
            inner: false,
            expand: false,
        });
    }
    if let Some(col) = d
        .columnas
        .iter()
        .position(|v| matches!(v.tipo, Category(_)))
        && ui
            .button(tr("Convertir a número", "Convert to number"))
            .clicked()
    {
        let i = d
            .columnas
            .iter()
            .position(|v| {
                let Category(labels) = &v.tipo else {
                    return false;
                };
                !v.nombre.eq_ignore_ascii_case("id")
                    && labels.iter().take(100).any(|s| {
                        c::parse_decimal(s, false).is_some() || c::parse_decimal(s, true).is_some()
                    })
            })
            .unwrap_or(col);
        app.sesion.descartar_importacion();
        app.prep.dialog = Some(clean(d, i, false));
    }
    ui.separator();
}
fn output_name(d: &Dataset, source: &str) -> String {
    let base = format!("{source}_num");
    let mut name = base.clone();
    let mut i = 2;
    while d.columnas.iter().any(|c| c.nombre == name) {
        name = format!("{base}_{i}");
        i += 1;
    }
    name
}
fn columns(ui: &mut egui::Ui, key: &str, d: &Dataset, index: &mut usize, text: bool) {
    egui::ComboBox::from_id_salt(key)
        .width(196.)
        .selected_text(&d.columnas[*index].nombre)
        .show_ui(ui, |ui| {
            for (i, v) in d.columnas.iter().enumerate() {
                if !text || matches!(v.tipo, Category(_)) {
                    ui.selectable_value(index, i, &v.nombre);
                }
            }
        });
}
pub fn mostrar(app: &mut App, ctx: &egui::Context) {
    let Some(mut dialog) = app.prep.dialog.take() else {
        return;
    };
    let Some(d) = app.doc.dataset.as_ref() else {
        return;
    };
    let busy = app.prep.pending.is_some();
    let mut cancel = false;
    let mut submit = None;
    let contents = |ui: &mut egui::Ui| {
        ui.set_width(448.);
        let mut ok = true;
        let title = match dialog {
            Dialog::Join { .. } => tr("Cruzar tablas", "Join tables"),
            _ => tr("Convertir a número", "Convert to number"),
        };
        ui.heading(title);
        ui.label(&d.nombre);
        ui.separator();
        match &mut dialog {
            Dialog::Join {
                right,
                a,
                b,
                inner,
                expand,
            } => {
                let old = (*right, *a);
                let tables = |i: usize| app.otros[i].doc.dataset.as_ref().unwrap();
                egui::ComboBox::from_label(tr("Segunda tabla", "Second table"))
                    .selected_text(&tables(*right).nombre)
                    .show_ui(ui, |ui| {
                        for (i, t) in app.otros.iter().enumerate() {
                            if let Some(r) = &t.doc.dataset {
                                ui.selectable_value(right, i, &r.nombre);
                            }
                        }
                    });
                let r = tables(*right);
                ui.horizontal(|ui| {
                    columns(ui, "left", d, a, false);
                    if old != (*right, *a) {
                        *b = same(r, &d.columnas[*a].nombre);
                        *expand = false;
                    }
                    ui.label("=");
                    columns(ui, "right", r, b, false);
                });
                ui.checkbox(
                    inner,
                    tr("Solo filas con coincidencia", "Matching rows only"),
                );
                ui.checkbox(
                    expand,
                    tr(
                        "Permitir varias filas por ID en la segunda tabla",
                        "Allow several rows per ID in the second table",
                    ),
                );
                ui.label(tr("Cada coincidencia genera una fila. Las claves vacías nunca coinciden. La columna match_id indica si hubo coincidencia (1) o no (0).","Each match creates a row. Empty keys never match. Column match_id marks matched (1) and unmatched (0) rows."));
            }
            Dialog::Clean {
                col,
                comma,
                invalid,
                draft,
                missing,
            } => {
                let old = (*col, *comma);
                ui.horizontal(|ui| {
                    columns(ui, "column", d, col, true);
                    ui.label("Decimal");
                    ui.selectable_value(comma, false, "1.5");
                    ui.selectable_value(comma, true, "1,5");
                });
                if old != (*col, *comma) {
                    dialog = clean(d, *col, *comma);
                    return;
                }
                let v = &d.columnas[*col];
                let Category(labels) = &v.tipo else { return };
                ui.label(format!(
                    "{} · {}",
                    tr("Nueva columna", "New column"),
                    output_name(d, &v.nombre)
                ));
                if !invalid.is_empty() {
                    ui.label(format!(
                        "{} · {}",
                        invalid.len(),
                        tr(
                            "Corrige cada valor distinto en todas sus filas",
                            "Correct each distinct value across all its rows"
                        )
                    ));
                    egui::ScrollArea::vertical().max_height(240.).show_rows(
                        ui,
                        28.,
                        invalid.len(),
                        |ui, range| {
                            for j in range {
                                let i = invalid[j];
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [210., 24.],
                                        egui::Label::new(&labels[i]).truncate(),
                                    )
                                    .on_hover_text(&labels[i]);
                                    ui.label(">");
                                    ui.add(
                                        egui::TextEdit::singleline(draft.entry(i).or_default())
                                            .id_salt(i)
                                            .hint_text(tr("Número", "Number")),
                                    );
                                });
                            }
                        },
                    );
                    ui.checkbox(
                        missing,
                        tr(
                            "Dejar sin dato los valores sin corregir",
                            "Mark uncorrected values as missing",
                        ),
                    );
                    let filled = draft.values().filter(|s| !s.trim().is_empty()).count();
                    ok = (*missing || filled == invalid.len())
                        && draft
                            .values()
                            .all(|s| s.trim().is_empty() || c::parse_decimal(s, *comma).is_some());
                }
            }
        }
        ui.separator();
        ui.label(tr(
            "Se conservan las tablas originales.",
            "Original tables are kept.",
        ));
        if let Importacion::Error { fallo, .. } = &app.sesion.importacion {
            {
                let err = &fallo.error;
                let m = crate::errores::traducir(err, &app.doc);
                ui.colored_label(ui.visuals().error_fg_color, m.detalle);
            }
        }
        ui.horizontal(|ui| {
            if busy {
                ui.spinner();
            }
            if ui
                .add_enabled(
                    ok && !busy,
                    egui::Button::new(tr("Crear tabla", "Create table")),
                )
                .clicked()
            {
                let op = match &dialog {
                    Dialog::Join {
                        right,
                        a,
                        b,
                        inner,
                        expand,
                    } => {
                        let r = app.otros[*right].doc.dataset.as_ref().unwrap();
                        Preparation::Match {
                            right: r.id.clone(),
                            left_key: d.columnas[*a].nombre.clone(),
                            right_key: r.columnas[*b].nombre.clone(),
                            only_matches: *inner,
                            expand: *expand,
                        }
                    }
                    Dialog::Clean {
                        col,
                        comma,
                        draft,
                        missing,
                        ..
                    } => {
                        let v = &d.columnas[*col];
                        let Category(labels) = &v.tipo else { return };
                        let name = output_name(d, &v.nombre);
                        Preparation::Numeric {
                            column: v.nombre.clone(),
                            name,
                            comma: *comma,
                            missing: *missing,
                            fixes: draft
                                .iter()
                                .filter_map(|(i, s)| {
                                    Some((labels[*i].clone(), c::parse_decimal(s, *comma)?))
                                })
                                .collect(),
                        }
                    }
                };
                submit = Some((
                    PathBuf::from(format!("{} {}.csv", title, app.otros.len() + 2)),
                    op,
                ));
            }
            cancel = ui.button(tr("Cancelar", "Cancel")).clicked();
        });
    };
    let modal = egui::Modal::new(egui::Id::unique("prepare")).show(ctx, contents);
    if cancel || modal.should_close() {
        app.sesion.descartar_importacion();
        app.prep.pending = None;
        return;
    }
    if let Some((path, operation)) = submit {
        app.prep.pending = Some(path.clone());
        app.sesion.importar_comando(
            path.clone(),
            c::Command::Prepare {
                dataset: d.id.clone(),
                path,
                operation,
            },
        );
    }
    app.prep.dialog = Some(dialog);
}
