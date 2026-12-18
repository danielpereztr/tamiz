use super::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::AtomicU64;
pub(super) type Models = Vec<(String, Vec<String>)>;
#[derive(Default, Clone)]
pub(super) struct Options {
    pub effort: String,
    tokens: Arc<AtomicU64>,
}
impl Options {
    pub fn record(&self, v: &Value) {
        let sum = v["total_tokens"].as_u64().unwrap_or_else(|| {
            v["input_tokens"]
                .as_u64()
                .unwrap_or_default()
                .saturating_add(v["output_tokens"].as_u64().unwrap_or_default())
        });
        self.tokens.fetch_add(sum, Ordering::Relaxed);
    }
}
pub(super) fn effort(ui: &mut Ui, i: usize, b: &mut Bot) {
    if i != 0 || b.api {
        return;
    }
    let Some((_, levels)) = b.levels.iter().find(|(model, _)| model == &b.model) else {
        b.options.effort.clear();
        return;
    };
    if !levels.contains(&b.options.effort) {
        b.options.effort.clear()
    }
    if levels.is_empty() {
        return;
    }
    let name = |s: &str| match s {
        "low" => tr("Bajo", "Low"),
        "medium" => tr("Medio", "Medium"),
        "high" => tr("Alto", "High"),
        "xhigh" => tr("Muy alto", "Very high"),
        "max" => tr("Máximo", "Maximum"),
        _ => tr("Automático", "Auto"),
    };
    egui::ComboBox::from_id_salt("effort")
        .selected_text(format!(
            "{} · {}",
            tr("Esfuerzo", "Effort"),
            name(&b.options.effort)
        ))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut b.options.effort, String::new(), name(""));
            for level in levels {
                ui.selectable_value(&mut b.options.effort, level.clone(), name(level));
            }
        });
}
#[derive(Default)]
pub(super) struct Quota {
    windows: Vec<(u64, u64)>,
    pending: Option<mpsc::Receiver<Vec<(u64, u64)>>>,
    checked: Option<Instant>,
}
impl Quota {
    pub fn refresh(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.checked = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(limits().unwrap_or_default());
        });
    }
}
fn limits() -> Option<Vec<(u64, u64)>> {
    let mut child = provider::command()
        .arg("app-server")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut input = child.stdin.take()?;
    let mut reader = BufReader::new(child.stdout.take()?);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for (id, method, params) in [
            (
                1,
                "initialize",
                json!({"clientInfo":{"name":"tamiz","version":env!("CARGO_PKG_VERSION")}}),
            ),
            (2, "account/rateLimits/read", json!({})),
        ] {
            if writeln!(
                input,
                "{}",
                json!({"id":id,"method":method,"params":params})
            )
            .is_err()
            {
                return;
            }
            for line in reader.by_ref().lines().map_while(Result::ok) {
                let Ok(v) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if v["id"] == id {
                    if id == 2 {
                        let _ = tx.send(v);
                    }
                    break;
                }
            }
        }
    });
    let result = rx.recv_timeout(Duration::from_secs(8));
    let _ = child.kill();
    let _ = child.wait();
    let v = result.ok()?;
    let q = &v["result"]["rateLimits"];
    Some(
        ["primary", "secondary"]
            .into_iter()
            .filter_map(|k| {
                Some((
                    q[k]["windowDurationMins"].as_u64()?,
                    100u64.saturating_sub(q[k]["usedPercent"].as_u64()?),
                ))
            })
            .collect(),
    )
}
pub(super) fn meter(ui: &mut Ui, i: usize, b: &mut Bot) {
    let tokens = b.options.tokens.load(Ordering::Relaxed);
    if tokens > 0 {
        ui.small(format!("{tokens} tokens · {}", tr("sesión", "session")));
    }
    if i != 0 || b.api {
        return;
    }
    let q = &mut b.quota;
    if q.checked
        .is_none_or(|t| t.elapsed() > Duration::from_secs(300))
        && b.models.iter().any(|m| m != "test-model")
    {
        q.refresh();
    }
    if let Some(rx) = &q.pending {
        match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                ui.ctx().request_repaint_after(Duration::from_millis(120))
            }
            result => {
                q.windows = result.unwrap_or_default();
                q.pending = None;
            }
        }
    }
    if q.windows.is_empty() {
        if q.checked.is_some() && q.pending.is_none() {
            ui.small(tr("Cuota no disponible", "Quota unavailable"));
        }
        return;
    }
    ui.horizontal(|ui| {
        ui.small(tr("Queda", "Left"));
        for &(minutes, left) in &q.windows {
            let period = if minutes % 1440 == 0 {
                format!("{} d", minutes / 1440)
            } else if minutes % 60 == 0 {
                format!("{} h", minutes / 60)
            } else {
                format!("{minutes} m")
            };
            ui.add(
                egui::ProgressBar::new(left as f32 / 100.)
                    .desired_width(96.)
                    .text(format!("{period} · {left}%")),
            );
        }
    });
}
#[test]
fn usage_fields() {
    let o = Options::default();
    o.record(&json!({"input_tokens":23,"output_tokens":5,"cached_input_tokens":9}));
    o.record(&json!({"total_tokens":8}));
    assert_eq!(o.tokens.load(Ordering::Relaxed), 36);
    if std::env::var_os("TAMIZ_TEST_QUOTA").is_some() {
        assert!(!limits().unwrap().is_empty());
    }
}
