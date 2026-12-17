use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestKind {
    OneT,
    PairedT,
    Welch,
    Student,
    Anova,
    Binomial,
    Proportions,
    ChiSquare,
    Fisher,
    McNemar,
    Pearson,
    Spearman,
    MannWhitney,
    Wilcoxon,
    KruskalWallis,
    Variance,
    VarianceRatio,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tail {
    #[default]
    Both,
    Less,
    Greater,
}
impl TestKind {
    pub fn single(self) -> bool {
        matches!(self, Self::OneT | Self::Binomial | Self::Variance)
    }
    pub fn grouped(self) -> bool {
        matches!(
            self,
            Self::Welch
                | Self::Student
                | Self::Anova
                | Self::MannWhitney
                | Self::KruskalWallis
                | Self::VarianceRatio
                | Self::Proportions
        )
    }
    pub fn categorical(self) -> bool {
        matches!(self, Self::ChiSquare | Self::Fisher)
    }
    pub fn omnibus(self) -> bool {
        matches!(
            self,
            Self::Anova | Self::KruskalWallis | Self::ChiSquare | Self::McNemar
        )
    }
    pub fn reference(self) -> Option<f64> {
        use TestKind::*;
        match self {
            OneT | PairedT | Student | Welch | Wilcoxon => Some(0.),
            Binomial => Some(0.5),
            Variance | VarianceRatio => Some(1.),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hypothesis {
    pub kind: TestKind,
    pub x: String,
    pub y: String,
    pub null: f64,
    pub alpha: f64,
    pub tail: Tail,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contingency {
    pub rows: Vec<String>,
    pub columns: Vec<String>,
    pub counts: Vec<Vec<f64>>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum GroupPlot {
    Points(Vec<f64>),
    Counts(Vec<u64>),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TestPlot {
    Groups {
        range: [f64; 2],
        distributions: Vec<GroupPlot>,
    },
    Histogram {
        lo: f64,
        hi: f64,
        bins: Vec<u64>,
    },
    Scatter {
        x: [f64; 2],
        y: [f64; 2],
        points: Vec<[f64; 2]>,
    },
    Changes {
        up: u64,
        down: u64,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TestReport {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plot: Option<TestPlot>,
    pub n: u64,
    pub missing: u64,
    pub p: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standardized: Option<f64>,
    pub statistic: f64,
    pub symbol: String,
    pub estimate: Option<f64>,
    pub interval: Option<[f64; 2]>,
    pub df: Vec<f64>,
    pub groups: Vec<(String, usize, f64)>,
    pub contingency: Option<Contingency>,
    pub sparse: bool,
    pub zeros: usize,
}
impl TestReport {
    pub fn metrics(&self) -> Vec<(&'static str, f64)> {
        let mut v = vec![("statistic", self.statistic), ("p", self.p)];
        if let Some(e) = self.estimate {
            v.push(("estimate", e))
        }
        if let Some([l, h]) = self.interval {
            v.extend([("lower", l), ("upper", h)])
        }
        v.extend(["df", "df2"].into_iter().zip(self.df.iter().copied()));
        v
    }
}
