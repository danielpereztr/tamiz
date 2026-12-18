use super::*;
use serde_json::{Value, json};
pub(super) fn picker(ui: &mut Ui, i: usize, b: &mut Bot) {
    if !b.api && i == 1 {
        ui.small(tr("Modelo elegido en Claude", "Model selected in Claude"));
        return;
    }
    if !b.api && b.models.is_empty() && !b.custom {
        return;
    }
    let choices = if !b.api {
        b.models.clone()
    } else {
        match i {
            0 => vec!["gpt-4.1-mini".into(), "gpt-4.1".into()],
            1 => vec!["claude-haiku-4-5".into(), "claude-sonnet-4-6".into()],
            _ => b.models.clone(),
        }
    };
    if b.model.is_empty() && !b.custom {
        b.model = choices.first().cloned().unwrap_or_default();
        b.custom = choices.is_empty();
    }
    let other = tr("Otro modelo…", "Other model…");
    egui::ComboBox::from_id_salt(("model", i))
        .width(ui.available_width().min(225.))
        .selected_text(if b.custom { other } else { &b.model })
        .show_ui(ui, |ui| {
            for name in choices {
                if ui
                    .selectable_label(!b.custom && b.model == name, &name)
                    .clicked()
                {
                    b.model = name;
                    b.custom = false;
                }
            }
            if ui.selectable_label(b.custom, other).clicked() {
                b.custom = true;
            }
        });
    if b.custom {
        ui.add(
            egui::TextEdit::singleline(&mut b.model)
                .hint_text(tr("Identificador del modelo", "Model ID")),
        );
    }
}

pub(super) fn memory(turns: &[(String, String)]) -> Vec<(String, String)> {
    let mut budget = 5000;
    let mut result = Vec::new();
    for (i, (q, a)) in turns.iter().rev().enumerate() {
        let limit = if i < 2 { 600 } else { 60 };
        let question: String = q.chars().take(limit.min(budget)).collect();
        budget -= question.chars().count();
        let answer: String = a.chars().take(limit.min(budget)).collect();
        budget -= answer.chars().count();
        result.push((question, answer));
        if budget == 0 {
            break;
        }
    }
    result.reverse();
    result
}

pub(super) fn profile(page: &vs_contract::Page) -> Value {
    let summaries: Vec<_> = page
        .columns
        .iter()
        .take(40)
        .enumerate()
        .map(|(i, _)| {
            let mut values: Vec<_> = page
                .rows
                .iter()
                .filter_map(|r| r.cells.get(i).copied().flatten())
                .collect();
            let n = values.len();
            values.sort_by(f64::total_cmp);
            let numeric = !page.categories.contains_key(&i);
            let mean = if numeric && n >= 5 {
                Some(values.iter().sum::<f64>() / n as f64)
            } else {
                None
            };
            values.dedup();
            json!([
                n,
                values.len(),
                mean,
                numeric && n >= 5 && values == [0., 1.]
            ])
        })
        .collect();
    json!({"total":page.total,"preview_rows":page.rows.len(),"preview_only_valid_distinct_mean_binary01":summaries})
}
