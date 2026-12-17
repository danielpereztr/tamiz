use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arithmetic {
    Standardize,
    Rank,
    MovingAverage { window: u16 },
    Logistic { threshold: u8 },
    Deep { hidden: u8, second: u8, epochs: u16 },
    Add,
    Subtract,
    Multiply,
    Divide,
    Square,
    Sqrt,
    Log,
    Abs,
    Linear,
    Multinomial,
    Ridge { lambda: u16 },
    Neighbors { k: u8 },
    Neural { hidden: u8, epochs: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum Statistic {
    CountValid,
    CountMissing,
    Sum,
    Min,
    Max,
    Range,
    Median,
    Quartiles,
    Percentile {
        percent: f64,
    },
    Iqr,
    Variance {
        #[serde(default)]
        population: bool,
    },
    StandardDeviation {
        #[serde(default)]
        population: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SummaryOutput {
    Count { value: u64 },
    Scalar { value: f64 },
    Quartiles { q1: f64, median: f64, q3: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderPoint {
    pub lower_position: u64,
    pub upper_position: u64,
    pub lower_value: f64,
    pub upper_value: f64,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum Explanation {
    Count,
    CompensatedSum,
    Extremes { min: f64, max: f64 },
    Type7 { points: Vec<OrderPoint> },
    Moments { mean: f64, denominator: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Data,
    Transform,
    Filter,
    Summary,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputKind {
    Table,
    Scalar,
    SeveralValues,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parameter {
    Dataset,
    NumericColumn,
    NewColumn,
    ArithmeticExpression,
    Predicate,
    Percent0To100,
    Population,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationSpec {
    pub id: &'static str,
    pub category: Category,
    pub table_input: bool,
    pub parameters: &'static [Parameter],
    pub output: OutputKind,
    pub available: bool,
    pub help_key: &'static str,
}

use Parameter::*;
macro_rules! spec {
    ($id:literal,$category:ident,$input:expr,$output:ident,$($param:ident),+) => {
        OperationSpec { id: $id, category: Category::$category, table_input: $input,
            parameters: &[$($param),+], output: OutputKind::$output, available: true, help_key: concat!("operation.",$id) }
    };
}

pub const OPERATIONS: &[OperationSpec] = &[
    spec!("source", Data, false, Table, Dataset),
    spec!(
        "derive",
        Transform,
        true,
        Table,
        NewColumn,
        ArithmeticExpression
    ),
    spec!("filter", Filter, true, Table, Predicate),
    spec!("assemble", Transform, true, Table, NumericColumn),
    spec!("select", Transform, true, Table, NumericColumn),
    spec!("long", Transform, true, Table, NumericColumn),
    spec!("sort", Transform, true, Table, NumericColumn),
    spec!("complete", Filter, true, Table, NumericColumn),
    spec!("distinct", Filter, true, Table, NumericColumn),
    spec!("mean", Summary, true, Scalar, NumericColumn),
    spec!("hypothesis", Summary, true, Scalar, NumericColumn),
    spec!(
        "covariance",
        Summary,
        true,
        Scalar,
        NumericColumn,
        NumericColumn
    ),
    spec!(
        "pearson",
        Summary,
        true,
        Scalar,
        NumericColumn,
        NumericColumn
    ),
    spec!("count_valid", Summary, true, Scalar, NumericColumn),
    spec!("count_missing", Summary, true, Scalar, NumericColumn),
    spec!("sum", Summary, true, Scalar, NumericColumn),
    spec!("min", Summary, true, Scalar, NumericColumn),
    spec!("max", Summary, true, Scalar, NumericColumn),
    spec!("range", Summary, true, Scalar, NumericColumn),
    spec!("median", Summary, true, Scalar, NumericColumn),
    spec!("quartiles", Summary, true, SeveralValues, NumericColumn),
    spec!(
        "percentile",
        Summary,
        true,
        Scalar,
        NumericColumn,
        Percent0To100
    ),
    spec!("iqr", Summary, true, Scalar, NumericColumn),
    spec!("variance", Summary, true, Scalar, NumericColumn, Population),
    spec!(
        "standard_deviation",
        Summary,
        true,
        Scalar,
        NumericColumn,
        Population
    ),
];
pub const ARITHMETIC_OPERATORS: &[Arithmetic] = &[
    Arithmetic::Add,
    Arithmetic::Subtract,
    Arithmetic::Multiply,
    Arithmetic::Divide,
    Arithmetic::Standardize,
    Arithmetic::Rank,
    Arithmetic::MovingAverage { window: 3 },
    Arithmetic::Square,
    Arithmetic::Sqrt,
    Arithmetic::Log,
    Arithmetic::Abs,
    Arithmetic::Linear,
    Arithmetic::Logistic { threshold: 50 },
    Arithmetic::Multinomial,
    Arithmetic::Ridge { lambda: 1 },
    Arithmetic::Neighbors { k: 5 },
    Arithmetic::Neural {
        hidden: 6,
        epochs: 150,
    },
];
pub const COMPARISONS: &[Comparison] = &[
    Comparison::Eq,
    Comparison::Ne,
    Comparison::Lt,
    Comparison::Le,
    Comparison::Gt,
    Comparison::Ge,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inputs {
    One,
    Two,
    Model,
}

impl Arithmetic {
    pub fn output_name(self) -> &'static str {
        match self {
            Self::Logistic { .. } => "probabilidad",
            Self::Multinomial => "clase_predicha",
            _ => "prediccion",
        }
    }

    pub fn inputs(self) -> Inputs {
        match self {
            Self::Multinomial
            | Self::Ridge { .. }
            | Self::Neighbors { .. }
            | Self::Linear
            | Self::Neural { .. }
            | Self::Logistic { .. }
            | Self::Deep { .. } => Inputs::Model,
            Self::Standardize
            | Self::Rank
            | Self::MovingAverage { .. }
            | Self::Abs
            | Self::Square
            | Self::Sqrt
            | Self::Log => Inputs::One,
            Self::Add | Self::Subtract | Self::Multiply | Self::Divide => Inputs::Two,
        }
    }
    pub fn is_model(self) -> bool {
        self.inputs() == Inputs::Model
    }
    pub fn is_unary(self) -> bool {
        self.inputs() == Inputs::One
    }
}

/// None indica que faltaba el valor necesario para evaluar la condición.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Condicion {
    Comparar(Comparison, f64),
    Entre(f64, f64),
    Presente,
    Ausente,
}
impl Condicion {
    pub fn evaluar(self, dato: Option<f64>) -> Option<bool> {
        Some(match self {
            Self::Comparar(op, n) => op.matches(dato?, n),
            Self::Entre(a, b) => (a..=b).contains(&dato?),
            Self::Presente => dato.is_some(),
            Self::Ausente => dato.is_none(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearFit {
    pub df: usize,
    pub residual_error: f64,
    pub r2: Option<f64>,
    pub adjusted: Option<f64>,
    pub f_test: Option<(f64, f64)>,
    /// Intercept first, then the same order as ModelReport::coefficients.
    pub terms: Vec<TermTest>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TermTest {
    pub se: f64,
    pub test: Option<(f64, f64)>,
    pub interval: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MulticlassReport {
    pub labels: Vec<String>,
    pub counts: Vec<Vec<usize>>,
    pub accuracy: f64,
    pub log_loss: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Network {
    pub inputs: Vec<String>,
    /// Each layer lists neurons, each with its incoming weights and bias.
    pub layers: Vec<Vec<(Vec<f64>, f64)>>,
    pub scaling: Vec<[f64; 2]>,
    pub output: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelReport {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<Network>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multiclass: Option<MulticlassReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<LinearFit>,
    pub coefficients: Vec<(String, f64)>,
    pub confusion: Option<[[usize; 2]; 2]>,
    pub history: Vec<[f64; 2]>,
    pub mae: f64,
    pub r_squared: Option<f64>,
    pub multiple: bool,
    pub training: usize,
    pub validation: usize,
    pub excluded: usize,
    pub slope: Option<f64>,
    pub intercept: Option<f64>,
    pub rmse: f64,
    pub baseline_rmse: f64,
    pub curve: Vec<[f64; 2]>,
    pub observations: Vec<[f64; 2]>,
}
