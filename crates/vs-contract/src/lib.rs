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
