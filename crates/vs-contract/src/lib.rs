mod catalog;
pub use catalog::*;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PredictorLink {
    pub branch: Request,
    pub column: String,
    pub key: String,
    pub unit: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub version: u32,
    pub revision: u64,
    pub target: String,
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    #[serde(flatten)]
    pub operation: Operation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Operation {
    Survival {
        input: String,
        spec: Survival,
    },
    Test {
        input: String,
        test: Hypothesis,
    },
    Join {
        input: String,
        name: String,
        link: Box<PredictorLink>,
    },
    Rename {
        input: String,
        names: std::collections::BTreeMap<String, String>,
    },
    Shape {
        input: String,
        kind: Shape,
        columns: Vec<String>,
    },
    Pair {
        input: String,
        x: String,
        y: String,
        correlation: bool,
    },
    Summary {
        input: String,
        column: String,
        statistic: Statistic,
    },

    Source {
        dataset: String,
    },
    Derive {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keep: Option<Vec<String>>,
        input: String,
        name: String,
        expr: Expression,
    },
    Filter {
        input: String,
        expr: Expression,
    },
    Mean {
        input: String,
        column: String,
        missing: Missing,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Expression {
    All {
        conditions: Vec<Expression>,
    },
    TextEquals {
        value: Operand,
        label: String,
    },
    Fit {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<Box<PredictorLink>>,
        inputs: Vec<String>,
        target: String,
        operator: Arithmetic,
    },
    Arithmetic {
        operator: Arithmetic,
        left: Operand,
        right: Operand,
    },
    Compare {
        operator: Comparison,
        left: Operand,
        right: Operand,
    },
    Between {
        value: Operand,
        lower: Operand,
        upper: Operand,
    },
    IsPresent {
        value: Operand,
    },
    IsMissing {
        value: Operand,
    },

    Mul {
        left: Operand,
        right: Operand,
    },
    Ge {
        left: Operand,
        right: Operand,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Operand {
    Column { column: String },
    Number { number: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Missing {
    Omit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Completed {
    pub version: u32,
    pub revision: u64,
    pub target: String,
    pub status: OkStatus,
    pub steps: Vec<Step>,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OkStatus {
    Ok,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Step {
    Survival {
        id: String,
        survival: std::sync::Arc<SurvivalReport>,
    },
    Test {
        id: String,
        report: Box<TestReport>,
    },
    Pair {
        id: String,
        n: u64,
        missing: u64,
        value: f64,
        correlation: bool,
    },
    Shaped {
        id: String,
        rows: u64,
        width: usize,
    },
    Model {
        id: String,
        rows: u64,
        report: Box<ModelReport>,
    },
    Summary {
        id: String,
        n: u64,
        missing: u64,
        statistic: Statistic,
        output: SummaryOutput,
        explanation: Explanation,
    },

    Mean {
        id: String,
        n: u64,
        missing: u64,
        sum: f64,
        value: f64,
    },
    Filter {
        id: String,
        rows: u64,
        excluded_false: u64,
        excluded_missing: u64,
    },
    Derive {
        id: String,
        rows: u64,
        missing_output: u64,
    },
    Source {
        id: String,
        rows: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Failed {
    pub version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub status: ErrorStatus,
    pub error: Diagnostic,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorStatus {
    Error,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub node: Option<String>,
    pub code: String,
    pub field: Option<String>,
    pub details: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub project: Option<String>,
    pub dataset: String,
    pub rows: u64,
    pub columns: Vec<Column>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub name: String,
    pub kind: ColumnType,
    pub missing: u64,
}
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnType {
    F64,
    Category(std::sync::Arc<Vec<String>>),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub categories: std::collections::BTreeMap<usize, std::sync::Arc<Vec<String>>>,
    pub revision: u64,
    pub node: String,
    pub total: u64,
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: u64,
    pub cells: Vec<Option<f64>>,
}

pub type JobId = u64;
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Prepare {
        dataset: String,
        path: PathBuf,
        operation: Preparation,
    },
    /// An already selected worksheet range, encoded in memory. The path is for display.
    ImportRange {
        path: PathBuf,
        csv: Vec<u8>,
    },
    Export {
        request: Request,
        path: PathBuf,
    },
    Save {
        dataset: String,
        path: PathBuf,
        header: String,
    },
    Import {
        path: PathBuf,
    },
    Evaluate(Request),
    Preview {
        request: Request,
        offset: u64,
        limit: u16,
    },
}
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub job_id: JobId,
    pub kind: EventKind,
}
#[derive(Debug, Clone, PartialEq)]
pub enum EventKind {
    Saved,
    Imported(Imported),
    Completed(Completed),
    Page(Page),
    Failed(Failed),
    Cancelled,
    Progress { fraction: Option<f32> },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineError {
    QueueFull,
    Disconnected,
    DuplicateJob,
}

pub trait Engine: Send {
    fn submit(&mut self, job_id: JobId, command: Command) -> Result<(), EngineError>;
    fn cancel(&mut self, job_id: JobId) -> Result<(), EngineError>;
    fn try_recv(&mut self) -> Result<Option<Event>, EngineError>;
}

/// Rechaza tanto el desbordamiento como el redondeo de un valor no nulo a cero.
pub fn finite_number(text: &str) -> Option<f64> {
    let value = text.parse::<f64>().ok()?;
    if !value.is_finite()
        || (value == 0.0
            && text
                .split(['e', 'E'])
                .next()?
                .bytes()
                .any(|b| matches!(b, b'1'..=b'9')))
    {
        return None;
    }
    Some(value)
}

pub const MAX_HEADER: usize = 2 * 1024 * 1024;

impl Comparison {
    pub fn matches(self, left: f64, right: f64) -> bool {
        match self {
            Self::Eq => left == right,
            Self::Ne => left != right,
            Self::Lt => left < right,
            Self::Le => left <= right,
            Self::Gt => left > right,
            Self::Ge => left >= right,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Assemble,
    Select,
    Long,
    Sort,
    Complete,
    Distinct,
}
impl Shape {
    pub fn id(self) -> &'static str {
        match self {
            Self::Assemble => "assemble",
            Self::Select => "select",
            Self::Long => "long",
            Self::Sort => "sort",
            Self::Complete => "complete",
            Self::Distinct => "distinct",
        }
    }
    pub fn output<'a>(
        self,
        input: impl IntoIterator<Item = &'a str>,
        chosen: &'a [String],
    ) -> Vec<&'a str> {
        match self {
            Self::Select | Self::Assemble => chosen.iter().map(String::as_str).collect(),
            Self::Long => input
                .into_iter()
                .filter(|s| !chosen.iter().any(|c| c == s))
                .chain(["variable", "valor"])
                .collect(),
            _ => input.into_iter().collect(),
        }
    }
}

impl Page {
    pub fn label(&self, row: &Row, index: usize) -> Option<&str> {
        let code = row.cells.get(index).copied().flatten()?;
        self.categories
            .get(&index)?
            .get(code as usize)
            .map(String::as_str)
    }
}
mod hypothesis;
pub use hypothesis::*;

/// Internal join by original source row. Never inferred from equal table lengths.
pub const SOURCE_ROW_KEY: &str = "\0tamiz:source-row";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Survival {
    pub time: String,
    pub event: String,
    pub method: SurvivalMethod,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SurvivalMethod {
    KaplanMeier,
    LogRank(String),
    Cox(Vec<String>),
}
impl Survival {
    pub fn columns(&self) -> Vec<&str> {
        let mut cols = vec![self.time.as_str(), self.event.as_str()];
        match &self.method {
            SurvivalMethod::KaplanMeier => (),
            SurvivalMethod::LogRank(g) => cols.push(g),
            SurvivalMethod::Cox(xs) => cols.extend(xs.iter().map(String::as_str)),
        }
        cols
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurvivalReport {
    pub n: u64,
    pub missing: u64,
    pub events: u64,
    pub curves: Vec<SurvivalCurve>,
    pub horizon: f64,
    pub concordance: Option<f64>,
    pub log_rank: Option<f64>,
    pub terms: Vec<Hazard>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurvivalCurve {
    pub name: String,
    pub n: u64,
    pub events: u64,
    pub median: Option<f64>,
    pub rmst: f64,
    pub points: Vec<SurvivalPoint>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurvivalPoint {
    pub time: f64,
    pub risk: u64,
    pub events: u64,
    pub censored: u64,
    pub probability: f64,
    pub lower: f64,
    pub upper: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hazard {
    pub name: String,
    pub beta: f64,
    pub se: f64,
    pub ratio: f64,
    pub lower: f64,
    pub upper: f64,
    pub p: f64,
}
impl SurvivalReport {
    pub fn metrics(&self) -> Vec<(String, f64)> {
        let mut m = vec![
            ("events".into(), self.events as f64),
            ("censored".into(), (self.n - self.events) as f64),
        ];
        if let Some(v) = self.concordance {
            m.push(("Harrell_C_in_sample".into(), v))
        }
        if let Some(p) = self.log_rank {
            m.push(("logrank_p".into(), p))
        }
        if !self.curves.is_empty() {
            m.push(("horizon".into(), self.horizon));
        }
        for c in &self.curves {
            m.push((format!("n_{}", c.name), c.n as f64));
            m.push((format!("events_{}", c.name), c.events as f64));
            if let Some(v) = c.median {
                m.push((format!("median_{}", c.name), v))
            }
            m.push((format!("RMST_{}", c.name), c.rmst));
        }
        for t in &self.terms {
            for (label, v) in [
                ("HR", t.ratio),
                ("lower95", t.lower),
                ("upper95", t.upper),
                ("p", t.p),
                ("beta", t.beta),
                ("SE", t.se),
            ] {
                m.push((format!("{label}_{}", t.name), v))
            }
        }
        m
    }
}

/// Materialize a new source without modifying either input.
#[derive(Debug, Clone, PartialEq)]
pub enum Preparation {
    Match {
        right: String,
        left_key: String,
        right_key: String,
        only_matches: bool,
        expand: bool,
    },
    Numeric {
        column: String,
        name: String,
        comma: bool,
        fixes: std::collections::BTreeMap<String, f64>,
        missing: bool,
    },
}
pub fn parse_decimal(s: &str, comma: bool) -> Option<f64> {
    let s = s.trim();
    if comma && s.contains('.') {
        return None;
    }
    if comma && s.contains(',') {
        finite_number(&s.replace(',', "."))
    } else {
        finite_number(s)
    }
}
