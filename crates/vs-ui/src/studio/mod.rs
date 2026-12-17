pub(crate) mod code;
mod mcp;
mod provider;
use crate::app::App;
use eframe::egui::{self, Ui};
pub use mcp::serve;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
type Stop = Arc<AtomicBool>;
type Reply = Result<String, String>;
fn tr(es: &'static str, en: &'static str) -> &'static str {
    if crate::textos::ingles() { en } else { es }
}
struct Job {
    rx: mpsc::Receiver<Reply>,
    stop: Stop,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
#[derive(Default)]
struct Bot {
    on: bool,
    api: bool,
    key: String,
    model: String,
    job: Option<Job>,
    answer: Option<Reply>,
    icons: [Option<egui::TextureHandle>; 2],
    question: String,
}
#[derive(Default)]
pub struct Studio {
    pub(crate) script: String,
    prompt: String,
    bots: [Bot; 3],
    context: Option<(String, u64)>,
    animation: Option<(Instant, Vec<String>)>,
    root: bool,
}
impl Studio {
    pub(crate) fn hidden(&self, id: &str) -> bool {
        self.animation.as_ref().is_some_and(|(start, ids)| {
            ids.iter()
                .position(|v| v == id)
                .is_some_and(|i| start.elapsed().as_millis() < i as u128 * 900 / ids.len() as u128)
        })
    }
}
pub(crate) fn tick(app: &mut App, ctx: &egui::Context) {
    let s = &mut app.studio;
    if let Some((start, _)) = &s.animation {
        if start.elapsed().as_secs() >= 1 {
            s.animation = None
        } else {
            ctx.request_repaint_after(Duration::from_millis(30))
        }
    }
    for bot in &mut s.bots {
        if let Some(job) = &bot.job {
            let reply = match job.rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Disconnected) => Err("Connection closed".into()),
                Err(_) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    continue;
                }
            };
            bot.answer = Some(reply);
            bot.job = None
        }
    }
}
const NAMES: [&str; 3] = ["ChatGPT", "Claude", "OpenCode Go"];
macro_rules! logo {
    ($name:literal) => {
        [
            include_bytes!(concat!("../../assets/providers/light-", $name, ".png")).as_slice(),
            include_bytes!(concat!("../../assets/providers/dark-", $name, ".png")).as_slice(),
        ]
    };
}
fn settings(ui: &mut Ui, i: usize, b: &mut Bot) {
    let dark = ui.visuals().dark_mode as usize;
    let tex = b.icons[dark].get_or_insert_with(|| {
        let ico = eframe::icon_data::from_png_bytes(
            [logo!("openai"), logo!("claude-color"), logo!("opencode")][i][dark],
        )
        .unwrap();
        ui.ctx().load_texture(
            NAMES[i],
            egui::ColorImage::from_rgba_unmultiplied(
                [ico.width as usize, ico.height as usize],
                &ico.rgba,
            ),
            Default::default(),
        )
    });
    ui.horizontal(|ui| {
        ui.image((tex.id(), egui::Vec2::splat(18.)));
        ui.checkbox(&mut b.on, NAMES[i]);
        if i == 2 {
            b.api = true
        } else if b.on && b.job.is_none() {
            ui.selectable_value(&mut b.api, false, ["Codex", "Desktop"][i]);
            ui.selectable_value(&mut b.api, true, "API");
        }
    });
    if b.on && b.job.is_none() {
        if b.api {
            let env = ["OPENAI_API_KEY", "ANTHROPIC_API_KEY", "OPENCODE_GO_API_KEY"][i];
            if b.model.is_empty() {
                b.model = ["gpt-4.1-mini", "claude-haiku-4-5", ""][i].into()
            }
            ui.add(egui::TextEdit::singleline(&mut b.model).hint_text(tr("Modelo", "Model")));
            ui.add(
                egui::TextEdit::singleline(&mut b.key)
                    .password(true)
                    .hint_text(env),
            );
        } else if i == 0 {
            ui.small(tr(
                "Usa tu sesión local de Codex · codex login",
                "Uses your local Codex session · codex login",
            ));
        } else {
            ui.small(tr("Añade el servidor a Claude Desktop y reinícialo. Tras enviar, pídele que lea y responda a Tamiz.","Add the server to Claude Desktop and restart it. After sending, ask it to read and reply to Tamiz."));
            if ui
                .button(tr("Copiar configuración MCP", "Copy MCP configuration"))
                .clicked()
                && let Ok(path) = std::env::current_exe()
            {
                ui.ctx().copy_text(
                    serde_json::json!({"mcpServers":{"tamiz":{"command":path,"args":["--mcp"]}}})
                        .to_string(),
                );
            }
        }
    }
}
pub(crate) fn panel(app: &mut App, ui: &mut Ui) {
    let Some(source) = app.doc.fuente() else {
        ui.label(tr("Abre una tabla", "Open a table"));
        return;
    };
    let mut s = std::mem::take(&mut app.studio);
    ui.checkbox(
        &mut s.root,
        tr("Usar la tabla original", "Use original table"),
    );
    let base = if s.root {
        None
    } else {
        app.sel
            .as_deref()
            .and_then(|id| app.doc.paso(id))
            .and_then(|p| {
                if p.op.tipo().produce_tabla() {
                    Some(&p.id)
                } else {
                    p.entrada.as_ref()
                }
            })
    }
    .unwrap_or(&source.id)
    .clone();
    let context = (base.clone(), app.sesion.revision());
    if s.context.as_ref() != Some(&context) {
        for b in &mut s.bots {
            b.job = None;
            b.answer = None;
            b.question.clear()
        }
        s.context = Some(context)
    }
    let columns = app.doc.columnas_salida(&base);
    let nums = app.doc.numericas(&base);
    ui.collapsing(
        format!(
            "{} · {} {}",
            base,
            columns.len(),
            tr("variables", "columns")
        ),
        |ui| {
            ui.label(columns.join(", "));
        },
    );
    ui.horizontal_wrapped(|ui| {
        if let Some(x) = nums.first() {
            for example in [
                Some(format!("mean({x})")),
                Some(format!("t.test({x})")),
                nums.get(1).map(|y| format!("lm({y} ~ {x})")),
            ]
            .into_iter()
            .flatten()
            {
                if ui.small_button(&example).clicked() {
                    if !s.script.is_empty() {
                        s.script.push('\n')
                    }
                    s.script.push_str(&example)
                }
            }
        }
    });
    let editor = ui.add(
        egui::TextEdit::multiline(&mut s.script)
            .code_editor()
            .desired_rows(4)
            .desired_width(f32::INFINITY)
            .hint_text("lm(y ~ x)"),
    );
    ui.collapsing(tr("Sintaxis · estilo R", "Syntax · R style"), |ui| {
        if crate::textos::ingles(){ui.small(code::GUIDE);}else{
ui.small("Hasta 24 pasos, uno por línea. Usa los nombres exactos. Los cálculos y filtros cambian la tabla de entrada. Cada análisis sale de la última tabla.");
ui.monospace("select(x,y)\nfilter(x > 0)\nz <- log(x)\nlm(y ~ z + x)\nt.test(x, mu=5)");
ui.small("Transformar · log, sqrt, abs, scale, rank, square\nResumir · mean, median, sd, var, sum, min, max, cor, cov\nModelos · lm, logit, neural, ridge, knn, multinom\nContrastes · t.test, paired, anova, chisq, fisher, spearman");
}
    });
    if !s.script.is_empty() {
        match code::plan(&app.doc, &base, &s.script) {
            Ok(plan) => {
                if ui
                    .button(format!(
                        "{} · {}",
                        tr("Ejecutar pasos", "Run steps"),
                        plan.ids.len()
                    ))
                    .clicked()
                {
                    app.editar(|d| *d = plan.doc);
                    app.seleccionar(plan.ids.last().cloned());
                    app.encuadrar = true;
                    s.animation = Some((Instant::now(), plan.ids));
                    s.script.clear();
                }
            }
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
        }
    }
    ui.separator();
    ui.strong(tr("Asistentes", "Assistants"));
    for (i, b) in s.bots.iter_mut().enumerate() {
        ui.push_id(i, |ui| settings(ui, i, b));
    }
    ui.add(
        egui::TextEdit::multiline(&mut s.prompt)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .char_limit(1800)
            .hint_text(tr(
                "¿Qué quieres calcular?",
                "What do you want to calculate?",
            )),
    );
    let schema = columns
        .iter()
        .take(80)
        .map(|c| (c.chars().take(80).collect::<String>(), nums.contains(c)))
        .collect::<Vec<_>>();
    ui.small(tr(
        "Se envían tu consulta, el último intercambio y hasta 80 nombres y tipos. Sin filas.",
        "Sends your question, last exchange and up to 80 column names and types. No rows.",
    ));
    let ready = !s.prompt.trim().is_empty()
        && s.bots.iter().any(|b| b.on)
        && s.bots
            .iter()
            .filter(|b| b.on)
            .all(|b| b.job.is_none() && (!b.api || !b.model.is_empty()));
    if ui
        .add_enabled(
            ready,
            egui::Button::new(tr("Enviar consulta", "Send question")),
        )
        .clicked()
    {
        let q = std::mem::take(&mut s.prompt);
        for (i, b) in s.bots.iter_mut().enumerate().filter(|(_, b)| b.on) {
            let prev = b
                .answer
                .take()
                .and_then(Result::ok)
                .map(|a| (b.question.clone(), a.chars().take(900).collect::<String>()));
            let prompt = format!(
                "Return only Tamiz commands, no markdown. Start with a short # explanation in {}. No tools. Never invent results. {} Data (name, numeric), previous exchange, task: {}",
                tr("Spanish", "English"),
                code::GUIDE,
                serde_json::json!([schema, prev, q])
            );
            let (tx, rx) = mpsc::channel();
            let stop = Stop::default();
            b.job = Some(Job {
                rx,
                stop: stop.clone(),
            });
            b.question = q.clone();
            let (key, model, local) = (b.key.clone(), b.model.clone(), !b.api);
            std::thread::spawn(move || {
                let _ = tx.send(provider::request(i, local, key, model, prompt, stop));
            });
        }
    }
    for (i, b) in s.bots.iter_mut().enumerate() {
        if b.job.is_none() && b.answer.is_none() {
            continue;
        }
        ui.separator();
        ui.strong(NAMES[i]);
        ui.label(&b.question);
        if b.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Esperando propuesta", "Awaiting proposal"));
                if ui.button(tr("Cancelar", "Cancel")).clicked() {
                    b.job = None
                }
            });
        }
        match &b.answer {
            Some(Ok(text)) => {
                ui.monospace(text);
                if ui.button(tr("Editar propuesta", "Edit proposal")).clicked() {
                    s.script = text
                        .lines()
                        .filter(|l| !l.trim().starts_with("```"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    editor.scroll_to_me(Some(egui::Align::TOP));
                    editor.request_focus();
                }
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            None => (),
        }
    }
    app.studio = s;
}
