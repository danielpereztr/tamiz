use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use vs_contract::*;

mod hypotheses;
mod prepare;
mod survival;
const MAX_CELLS: usize = 20_000_000;
const BLOCK: usize = 4096;

#[derive(Clone, Default)]
struct Table {
    columns: Vec<(String, Arc<Data>)>,
    len: usize,
    selected: Option<Arc<Vec<usize>>>,
}

#[derive(Default)]
struct Data {
    labels: Option<Arc<Vec<String>>>,
    values: Vec<f64>,
    valid: Vec<bool>,
    missing: u64,
}

fn intern(dict: &mut HashMap<String, usize>, cell: &str) -> f64 {
    if let Some(code) = dict.get(cell) {
        return *code as f64;
    }
    let code = dict.len();
    dict.insert(cell.to_owned(), code);
    code as f64
}

impl Data {
    fn push(&mut self, value: Option<f64>) {
        self.values.push(value.unwrap_or_default());
        self.valid.push(value.is_some());
        self.missing += u64::from(value.is_none());
    }

    fn get(&self, row: usize) -> Option<f64> {
        self.valid[row].then_some(self.values[row])
    }
}

impl Table {
    fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.count()).map(|i| self.selected.as_ref().map_or(i, |rows| rows[i]))
    }

    fn count(&self) -> usize {
        self.selected.as_ref().map_or(self.len, |rows| rows.len())
    }

    fn column(&self, name: &str) -> &Data {
        self.columns
            .iter()
            .find(|(key, _)| key == name)
            .unwrap()
            .1
            .as_ref()
    }
}

#[derive(Default)]
pub(super) struct Session {
    tables: HashMap<String, Table>,
    cells: usize,
    next_dataset: u64,
    last_model: Option<(Vec<Node>, Table, Vec<Step>)>,
}

#[derive(Debug)]
enum Failure {
    Cancelled,
    Diagnostic(Diagnostic),
}
type Result<T> = std::result::Result<T, Failure>;

fn diagnostic(code: &str, node: Option<&str>, field: Option<&str>, details: Value) -> Failure {
    Failure::Diagnostic(Diagnostic {
        code: code.into(),
        node: node.map(str::to_owned),
        field: field.map(str::to_owned),
        details,
    })
}

fn check(cancelled: &AtomicBool) -> Result<()> {
    if cancelled.load(Ordering::Relaxed) {
        Err(Failure::Cancelled)
    } else {
        Ok(())
    }
}

impl Session {
    pub(super) fn execute(&mut self, command: Command, cancelled: &AtomicBool) -> EventKind {
        let request = match &command {
            Command::Prepare { .. }
            | Command::Save { .. }
            | Command::Import { .. }
            | Command::ImportRange { .. } => None,
            Command::Export { request, .. }
            | Command::Evaluate(request)
            | Command::Preview { request, .. } => Some(request),
        };
        let result = check(cancelled).and_then(|()| match &command {
            Command::Save {
                dataset,
                path,
                header,
            } => self.save(dataset, path, header, cancelled),
            Command::Prepare {
                dataset,
                path,
                operation,
            } => self
                .prepare(dataset, path, operation, cancelled)
                .map(EventKind::Imported),
            Command::Import { path } => self.import(path, cancelled).map(EventKind::Imported),
            Command::ImportRange { path, csv } => self
                .read_table(path, std::io::Cursor::new(csv), None, cancelled)
                .map(EventKind::Imported),
            Command::Export { request, path } => {
                self.evaluate(request, None, Some(path), cancelled)
            }
            Command::Evaluate(request) => self.evaluate(request, None, None, cancelled),
            Command::Preview {
                request,
                offset,
                limit,
            } => self.evaluate(request, Some((*offset, *limit)), None, cancelled),
        });
        match result {
            Ok(event) => event,
            Err(Failure::Cancelled) => EventKind::Cancelled,
            Err(Failure::Diagnostic(error)) => EventKind::Failed(Failed {
                version: VERSION,
                revision: request.map(|r| r.revision),
                target: request.map(|r| r.target.clone()),
                status: ErrorStatus::Error,
                error,
            }),
        }
    }

    fn save(
        &self,
        dataset: &str,
        path: &Path,
        header: &str,
        cancelled: &AtomicBool,
    ) -> Result<EventKind> {
        let error = || diagnostic("SAVE_FAILED", None, Some("path"), json!({}));
        let table = self.tables.get(dataset).ok_or_else(error)?;
        Self::write_file(table, path, Some(header), None, cancelled)
    }

    fn write_file(
        table: &Table,
        path: &Path,
        header: Option<&str>,
        step: Option<&Step>,
        cancelled: &AtomicBool,
    ) -> Result<EventKind> {
        let error = || diagnostic("SAVE_FAILED", None, Some("path"), json!({}));
        let extension = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if (header.is_some() && extension != "tamiz")
            || (header.is_none()
                && !matches!(extension.as_str(), "csv" | "xlsx" | "rds" | "dta" | "sav"))
            || header.is_some_and(|h| h.len() > MAX_HEADER || h.contains(['\n', '\r']))
        {
            return Err(error());
        }
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or_else(error)?)
            .map_err(|_| error())?;
        if let Some(h) = header {
            writeln!(tmp, "{h}").map_err(|_| error())?;
        }
        {
            let mut writer = csv::WriterBuilder::new()
                .has_headers(false)
                .from_writer(&mut tmp);
            let metrics;
            let result = match step {
                Some(Step::Mean {
                    value, n, missing, ..
                }) => Some((*n, *missing, vec![("media", *value)])),
                Some(Step::Survival { survival: r, .. }) => {
                    metrics = r.metrics();
                    Some((
                        r.n,
                        r.missing,
                        metrics.iter().map(|(s, v)| (s.as_str(), *v)).collect(),
                    ))
                }
                Some(Step::Test { report, .. }) => {
                    Some((report.n, report.missing, report.metrics()))
                }
                Some(Step::Pair {
                    value,
                    correlation,
                    n,
                    missing,
                    ..
                }) => Some((
                    *n,
                    *missing,
                    vec![(
                        if *correlation {
                            "pearson"
                        } else {
                            "covarianza"
                        },
                        *value,
                    )],
                )),
                Some(Step::Summary {
                    output, n, missing, ..
                }) => Some((
                    *n,
                    *missing,
                    match output {
                        SummaryOutput::Count { value } => vec![("recuento", *value as f64)],
                        SummaryOutput::Scalar { value } => vec![("resultado", *value)],
                        SummaryOutput::Quartiles { q1, median, q3 } => {
                            vec![("Q1", *q1), ("mediana", *median), ("Q3", *q3)]
                        }
                    },
                )),
                _ => None,
            };
            if let Some((n, missing, values)) = result {
                writer
                    .write_record(
                        ["n", "ausentes"]
                            .into_iter()
                            .chain(values.iter().map(|(k, _)| *k)),
                    )
                    .map_err(|_| error())?;
                writer
                    .write_record(
                        [n.to_string(), missing.to_string()]
                            .into_iter()
                            .chain(values.iter().map(|(_, v)| v.to_string())),
                    )
                    .map_err(|_| error())?;
            } else {
                if table.columns.is_empty() {
                    return Err(error());
                }
                writer
                    .write_record(table.columns.iter().map(|(name, _)| name))
                    .map_err(|_| error())?;
                for (i, row) in table.rows().enumerate() {
                    if i % BLOCK == 0 {
                        check(cancelled)?;
                    }
                    for (_, col) in &table.columns {
                        match (col.get(row), &col.labels) {
                            (None, _) => writer.write_field(""),
                            (Some(v), Some(labels)) => writer.write_field(&labels[v as usize]),
                            // Keep large numeric values distinct from digit-only identifiers.
                            (Some(v), None) if header.is_some() && v >= 1e15 => {
                                writer.write_field(format!("{v:e}"))
                            }
                            (Some(v), None) => writer.write_field(v.to_string()),
                        }
                        .map_err(|_| error())?;
                    }
                    writer.write_record(None::<&[u8]>).map_err(|_| error())?;
                }
            }
            writer.flush().map_err(|_| error())?;
        }
        let tmp = if header.is_none() && extension != "csv" {
            check(cancelled)?;
            let out = tempfile::Builder::new()
                .suffix(&format!(".{extension}"))
                .tempfile_in(path.parent().ok_or_else(error)?)
                .map_err(|_| error())?;
            let types = if matches!(
                step,
                Some(
                    Step::Survival { .. }
                        | Step::Test { .. }
                        | Step::Mean { .. }
                        | Step::Pair { .. }
                        | Step::Summary { .. }
                )
            ) {
                "-".into()
            } else {
                table
                    .columns
                    .iter()
                    .map(|(_, d)| if d.labels.is_some() { 'c' } else { 'n' })
                    .collect::<String>()
            };
            let result = std::process::Command::new("Rscript")
                .args(["--vanilla", "-e", include_str!("export.R")])
                .arg(tmp.path())
                .arg(out.path())
                .arg(&extension)
                .arg(types)
                .output()
                .map_err(|_| error())?;
            if !result.status.success() {
                eprintln!("{}", String::from_utf8_lossy(&result.stderr));
                return Err(error());
            }
            out
        } else {
            tmp
        };
        let file = tmp.as_file();
        if header.is_some() && file.metadata().map_err(|_| error())?.len() > 256 * 1024 * 1024 {
            return Err(error());
        }
        file.sync_all().map_err(|_| error())?;
        check(cancelled)?;
        tmp.persist(path).map_err(|_| error())?;
        Ok(EventKind::Saved)
    }

    fn import(&mut self, path: &Path, cancelled: &AtomicBool) -> Result<Imported> {
        let io = || diagnostic("SOURCE_UNAVAILABLE", None, Some("path"), json!({}));
        let limit = || diagnostic("RESOURCE_LIMIT", None, None, json!({}));
        let metadata = std::fs::metadata(path).map_err(|_| io())?;
        if !metadata.is_file() {
            return Err(io());
        }
        if metadata.len() > 256 * 1024 * 1024 {
            return Err(limit());
        }
        let file = std::fs::File::open(path).map_err(|_| io())?;
        let mut file = BufReader::new(file);
        let project = if path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("tamiz") || x.eq_ignore_ascii_case("vstats"))
        {
            let mut header = String::new();
            (&mut file)
                .take(MAX_HEADER as u64 + 1)
                .read_line(&mut header)
                .map_err(|_| io())?;
            if !header.ends_with('\n') {
                return Err(limit());
            }
            Some(header)
        } else {
            None
        };
        self.read_table(path, file, project, cancelled)
    }

    fn read_table(
        &mut self,
        path: &Path,
        mut file: impl Read + Seek,
        project: Option<String>,
        cancelled: &AtomicBool,
    ) -> Result<Imported> {
        let io = || diagnostic("SOURCE_UNAVAILABLE", None, Some("path"), json!({}));
        let csv_error = |err: csv::Error| {
            if err.is_io_error() {
                return io();
            }
            diagnostic(
                "INVALID_CSV",
                None,
                Some("path"),
                json!({"row": err.position().map(csv::Position::line)}),
            )
        };

        let limit = || diagnostic("RESOURCE_LIMIT", None, None, json!({}));
        let start = file.stream_position().map_err(|_| io())?;
        let mut reader = csv::Reader::from_reader(crate::records::Records::new(&mut file));
        let names = reader.headers().map_err(csv_error)?.clone();
        let unique: HashSet<_> = names.iter().collect();
        if names.is_empty()
            || unique.len() != names.len()
            || names.iter().any(|name| name.trim().is_empty())
        {
            return Err(diagnostic(
                "INVALID_CSV",
                None,
                Some("header"),
                json!({"row":1}),
            ));
        }
        if names.len() > 1024 {
            return Err(limit());
        }
        let mut columns: Vec<Data> = (0..names.len()).map(|_| Data::default()).collect();
        let mut dictionaries = vec![None::<HashMap<String, usize>>; names.len()];
        let mut record = csv::StringRecord::new();
        let mut rows = 0;
        let mut mixed = Vec::new();
        while reader.read_record(&mut record).map_err(csv_error)? {
            if rows % BLOCK == 0 {
                check(cancelled)?;
            }
            rows += 1;
            if rows > (MAX_CELLS - self.cells) / names.len() {
                return Err(limit());
            }
            for (index, (data, cell)) in columns.iter_mut().zip(record.iter()).enumerate() {
                if cell.is_empty() {
                    data.push(None);
                    continue;
                }
                if dictionaries[index].is_none() {
                    let identifier = cell.len() > 1
                        && (cell.starts_with('0') || cell.len() > 15)
                        && cell.bytes().all(|b| b.is_ascii_digit());
                    if !identifier && let Some(n) = finite_number(cell) {
                        data.push(Some(n));
                        continue;
                    }
                    if !identifier && cell.parse::<f64>().is_ok() {
                        return Err(diagnostic(
                            "INVALID_CSV",
                            None,
                            Some("path"),
                            json!({"row":rows+1,"column":index+1}),
                        ));
                    }
                    if data.missing < (rows - 1) as u64 {
                        mixed.push(index);
                    }
                }
                let dict = dictionaries[index].get_or_insert_with(HashMap::new);
                data.push(Some(intern(dict, cell)));
            }
        }
        drop(reader);
        // Only re-read columns that started numeric and later contained text.
        // This preserves the original spelling of identifiers such as 001.
        if !mixed.is_empty() {
            file.seek(SeekFrom::Start(start)).map_err(|_| io())?;
            let mut reader = csv::Reader::from_reader(crate::records::Records::new(file));
            if reader.headers().map_err(csv_error)? != &names {
                return Err(io());
            }
            for &i in &mixed {
                columns[i] = Data::default();
            }
            let mut count = 0;
            while reader.read_record(&mut record).map_err(csv_error)? {
                if count % BLOCK == 0 {
                    check(cancelled)?;
                }
                count += 1;
                if count > rows {
                    return Err(io());
                }
                for &i in &mixed {
                    let cell = &record[i];
                    columns[i].push(
                        (!cell.is_empty()).then(|| intern(dictionaries[i].as_mut().unwrap(), cell)),
                    );
                }
            }
            if count != rows {
                return Err(io());
            }
        }
        for (data, dict) in columns.iter_mut().zip(dictionaries) {
            if let Some(dict) = dict {
                let mut labels = vec![String::new(); dict.len()];
                for (s, index) in dict {
                    labels[index] = s;
                }
                data.labels = Some(Arc::new(labels));
            }
        }
        check(cancelled)?;
        let columns: Vec<_> = names
            .iter()
            .map(str::to_owned)
            .zip(columns.into_iter().map(Arc::new))
            .collect();
        Ok(self.register(path, project, rows, columns))
    }
    fn register(
        &mut self,
        path: &Path,
        project: Option<String>,
        rows: usize,
        columns: Vec<(String, Arc<Data>)>,
    ) -> Imported {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("dataset");
        let mut dataset = stem.to_owned();
        while self.tables.contains_key(&dataset) {
            self.next_dataset += 1;
            dataset = format!("{stem}-{}", self.next_dataset);
        }
        let metadata = columns
            .iter()
            .map(|(name, data)| Column {
                name: name.clone(),
                kind: data
                    .labels
                    .clone()
                    .map_or(ColumnType::F64, ColumnType::Category),
                missing: data.missing,
            })
            .collect();
        self.cells += rows * columns.len();
        self.tables.insert(
            dataset.clone(),
            Table {
                columns,
                len: rows,
                selected: None,
            },
        );
        Imported {
            project,
            dataset,
            rows: rows as u64,
            columns: metadata,
        }
    }

    fn linked_table(
        &mut self,
        link: &PredictorLink,
        main: &[&Node],
        id: &str,
        cancelled: &AtomicBool,
    ) -> Result<Table> {
        let branch = self.plan(&link.branch)?;
        if link.key == SOURCE_ROW_KEY
            && (main[0].operation != branch[0].operation
                || main.iter().chain(&branch).any(|n| {
                    matches!(
                        n.operation,
                        Operation::Shape {
                            kind: Shape::Long,
                            ..
                        }
                    )
                }))
        {
            return Err(diagnostic("INVALID_PAIR_KEY", Some(id), None, json!({})));
        }
        if branch.iter().any(|n| {
            matches!(
                n.operation,
                Operation::Derive {
                    expr: Expression::Fit { link: Some(_), .. },
                    ..
                } | Operation::Join { .. }
                    | Operation::Survival { .. }
                    | Operation::Test { .. }
                    | Operation::Mean { .. }
                    | Operation::Summary { .. }
            )
        }) {
            return Err(diagnostic("INVALID_GRAPH", Some(id), None, json!({})));
        }
        let (other, _) = self.materialize(&branch, cancelled)?;
        Ok(other)
    }
    fn materialize(
        &mut self,
        plan: &[&Node],
        cancelled: &AtomicBool,
    ) -> Result<(Table, Vec<Step>)> {
        let mut table = Table::default();
        let mut steps = Vec::new();
        // Dataset identifiers are immutable for this session. Reuse the last
        // fitted prefix for preview pages and new downstream operations.
        if let Some((nodes, previous, results)) = &self.last_model
            && plan.iter().copied().take(nodes.len()).eq(nodes.iter())
        {
            table = previous.clone();
            steps = results.clone();
        }
        for Node { id, operation } in plan.iter().copied().skip(steps.len()) {
            check(cancelled)?;
            let overflow = || diagnostic("NUMERIC_OVERFLOW", Some(id), None, json!({}));
            let numeric = |name: &str| -> Result<()> {
                if table.column(name).labels.is_some() {
                    Err(diagnostic(
                        "NON_NUMERIC",
                        Some(id),
                        Some("column"),
                        json!({"column":name}),
                    ))
                } else {
                    Ok(())
                }
            };
            match operation {
                Operation::Summary {
                    statistic: Statistic::CountValid | Statistic::CountMissing,
                    ..
                } => {}
                Operation::Mean { column, .. } | Operation::Summary { column, .. } => {
                    numeric(column)?
                }
                Operation::Survival { spec, .. } => {
                    numeric(&spec.time)?;
                    numeric(&spec.event)?;
                    if let SurvivalMethod::Cox(xs) = &spec.method {
                        for x in xs {
                            numeric(x)?;
                        }
                    }
                }
                Operation::Test { test, .. } => {
                    if !test.kind.categorical() {
                        numeric(&test.x)?;
                        if !test.kind.single() && !test.kind.grouped() {
                            numeric(&test.y)?;
                        }
                    }
                }
                Operation::Pair { x, y, .. } => {
                    numeric(x)?;
                    numeric(y)?;
                }
                Operation::Shape {
                    kind: Shape::Long,
                    columns,
                    ..
                } => {
                    for name in columns {
                        numeric(name)?;
                    }
                }
                Operation::Derive {
                    expr:
                        Expression::Fit {
                            inputs,
                            target,
                            link,
                            operator,
                        },
                    ..
                } => {
                    if *operator != Arithmetic::Multinomial {
                        numeric(target)?;
                    }
                    for name in inputs.iter().skip(usize::from(link.is_some())) {
                        numeric(name)?;
                    }
                }
                Operation::Derive { expr, .. } | Operation::Filter { expr, .. } => {
                    for condition in conditions(expr) {
                        if matches!(
                            condition,
                            Expression::IsPresent { .. } | Expression::IsMissing { .. }
                        ) {
                            continue;
                        }
                        for operand in expression_operands(condition).into_iter().flatten() {
                            if let Operand::Column { column } = operand {
                                if matches!(condition, Expression::TextEquals { .. }) {
                                    if table.column(column).labels.is_none() {
                                        return Err(diagnostic(
                                            "TYPE_MISMATCH",
                                            Some(id),
                                            Some("column"),
                                            json!({}),
                                        ));
                                    }
                                } else {
                                    numeric(column)?
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
            steps.push(match operation {
                Operation::Join { name, link, .. } => {
                    if table.len > MAX_CELLS / (table.columns.len() + 1) {
                        return Err(diagnostic("RESOURCE_LIMIT", Some(id), None, json!({})));
                    }
                    let other = self.linked_table(link, plan, id, cancelled)?;
                    align(&mut table, &other, link, name, id, cancelled)?;
                    Step::Shaped {
                        id: id.clone(),
                        rows: table.count() as u64,
                        width: table.columns.len(),
                    }
                }
                Operation::Rename { names, .. } => {
                    for (name, _) in &mut table.columns {
                        if let Some(new) = names.get(name) {
                            *name = new.clone()
                        }
                    }
                    Step::Shaped {
                        id: id.clone(),
                        rows: table.count() as u64,
                        width: table.columns.len(),
                    }
                }
                Operation::Shape { kind, columns, .. } => {
                    if *kind == Shape::Assemble
                        && let Operation::Source { dataset } = &plan[0].operation
                    {
                        // Only the planner can authorize original columns. Filters
                        // and sorting keep source indices, long format resets them.
                        for name in columns {
                            if !table.columns.iter().any(|(n, _)| n == name) {
                                let original = self.tables[dataset]
                                    .columns
                                    .iter()
                                    .find(|(n, _)| n == name)
                                    .ok_or_else(|| {
                                        diagnostic(
                                            "UNKNOWN_COLUMN",
                                            Some(id),
                                            Some("columns"),
                                            json!({}),
                                        )
                                    })?;
                                table.columns.push(original.clone());
                            }
                        }
                    }
                    reshape(&mut table, id, *kind, columns, cancelled)?;
                    Step::Shaped {
                        id: id.clone(),
                        rows: table.count() as u64,
                        width: table.columns.len(),
                    }
                }
                Operation::Survival { spec, .. } => survival::run(&table, id, spec, cancelled)?,
                Operation::Test { test, .. } => hypotheses::run(&table, id, test, cancelled)?,
                Operation::Pair {
                    x, y, correlation, ..
                } => pair(&table, id, x, y, *correlation, cancelled)?,
                Operation::Source { dataset } => {
                    table = self.tables[dataset].clone();
                    Step::Source {
                        id: id.clone(),
                        rows: table.len as u64,
                    }
                }
                Operation::Derive {
                    name,
                    expr:
                        Expression::Arithmetic {
                            operator,
                            left,
                            right,
                        },
                    ..
                } if operator.is_model() => {
                    let (Operand::Column { column: x }, Operand::Column { column: y }) =
                        (left, right)
                    else {
                        return Err(diagnostic(
                            "MODEL_COLUMNS",
                            Some(id),
                            Some("expr"),
                            json!({}),
                        ));
                    };
                    if table.len > MAX_CELLS / (table.columns.len() + 1) {
                        return Err(diagnostic("RESOURCE_LIMIT", Some(id), None, json!({})));
                    }
                    let (predictions, report) =
                        models::fit(&table, id, std::slice::from_ref(x), y, *operator, cancelled)?;
                    table.columns.push((name.clone(), Arc::new(predictions)));
                    Step::Model {
                        id: id.clone(),
                        rows: table.count() as u64,
                        report: Box::new(report),
                    }
                }
                Operation::Derive {
                    name,
                    expr:
                        Expression::Fit {
                            link,
                            inputs,
                            target,
                            operator,
                        },
                    ..
                } => {
                    if table.len > MAX_CELLS / (table.columns.len() + 1) {
                        return Err(diagnostic("RESOURCE_LIMIT", Some(id), None, json!({})));
                    }
                    if let Some(link) = link {
                        if table.len > MAX_CELLS / (table.columns.len() + 2) {
                            return Err(diagnostic("RESOURCE_LIMIT", Some(id), None, json!({})));
                        }
                        if link.key == *target || link.key == link.column {
                            return Err(diagnostic("INVALID_PAIR_KEY", Some(id), None, json!({})));
                        }
                        let other = self.linked_table(link, plan, id, cancelled)?;
                        align(&mut table, &other, link, &inputs[0], id, cancelled)?;
                        if table.columns.last().unwrap().1.labels.is_some() {
                            return Err(diagnostic(
                                "NON_NUMERIC",
                                Some(id),
                                Some("column"),
                                json!({"column":link.column}),
                            ));
                        }
                    }
                    let (data, report) =
                        models::fit(&table, id, inputs, target, *operator, cancelled)?;
                    table.columns.push((name.clone(), Arc::new(data)));
                    Step::Model {
                        id: id.clone(),
                        rows: table.count() as u64,
                        report: Box::new(report),
                    }
                }
                Operation::Derive {
                    name,
                    expr:
                        Expression::Arithmetic {
                            operator:
                                operator @ (Arithmetic::Standardize
                                | Arithmetic::Rank
                                | Arithmetic::MovingAverage { .. }),
                            left,
                            ..
                        },
                    ..
                } => {
                    let Operand::Column { column } = left else {
                        return Err(diagnostic(
                            "TYPE_MISMATCH",
                            Some(id),
                            Some("expr"),
                            json!({}),
                        ));
                    };
                    if table.len > MAX_CELLS / (table.columns.len() + 1) {
                        return Err(diagnostic("RESOURCE_LIMIT", Some(id), None, json!({})));
                    }
                    let data = transform::apply(&table, column, *operator, id, cancelled)?;
                    let missing_output = data.missing;
                    table.columns.push((name.clone(), Arc::new(data)));
                    Step::Derive {
                        id: id.clone(),
                        rows: table.count() as u64,
                        missing_output,
                    }
                }
                Operation::Derive { name, expr, .. } => {
                    if table.len > MAX_CELLS / (table.columns.len() + 1) {
                        return Err(diagnostic("RESOURCE_LIMIT", Some(id), None, json!({})));
                    }
                    let evaluate = compile(expr, &table);
                    let mut data = Data {
                        labels: None,
                        values: vec![0.0; table.len],
                        valid: vec![false; table.len],
                        missing: 0,
                    };
                    for (index, row) in table.rows().enumerate() {
                        if index % BLOCK == 0 {
                            check(cancelled)?;
                        }
                        if let Some(value) = evaluate(row).map_err(|code| {
                            diagnostic(code, Some(id), Some("expr"), json!({"row":row+1}))
                        })? {
                            if !value.is_finite() {
                                return Err(diagnostic(
                                    "NUMERIC_OVERFLOW",
                                    Some(id),
                                    Some("expr"),
                                    json!({"row":row+1}),
                                ));
                            }
                            data.values[row] = value;
                            data.valid[row] = true;
                        } else {
                            data.missing += 1;
                        }
                    }
                    let missing_output = data.missing;
                    table.columns.push((name.clone(), Arc::new(data)));
                    Step::Derive {
                        id: id.clone(),
                        rows: table.count() as u64,
                        missing_output,
                    }
                }
                Operation::Filter { expr, .. } => {
                    let tests: Vec<_> = conditions(expr)
                        .iter()
                        .map(|c| compile(c, &table))
                        .collect();
                    let evaluate = |row| {
                        let mut result = Some(1.);
                        for test in &tests {
                            match test(row)? {
                                Some(1.) => {}
                                Some(_) => return Ok(Some(0.)),
                                None => result = None,
                            }
                        }
                        Ok::<_, &'static str>(result)
                    };
                    let mut rows = Vec::new();
                    let (mut excluded_false, mut excluded_missing) = (0, 0);
                    for (index, row) in table.rows().enumerate() {
                        if index % BLOCK == 0 {
                            check(cancelled)?;
                        }
                        match evaluate(row).map_err(|code| {
                            diagnostic(code, Some(id), Some("expr"), json!({"row":row+1}))
                        })? {
                            Some(1.0) => rows.push(row),
                            Some(_) => excluded_false += 1,
                            None => excluded_missing += 1,
                        }
                    }
                    drop(tests);
                    let count = rows.len() as u64;
                    table.selected = Some(Arc::new(rows));
                    Step::Filter {
                        id: id.clone(),
                        rows: count,
                        excluded_false,
                        excluded_missing,
                    }
                }
                Operation::Summary {
                    column, statistic, ..
                } => summarize(&table, id, column, *statistic, cancelled)?,
                Operation::Mean { column, .. } => {
                    let source = table.column(column);
                    let (mut sum, mut n) = (Compensated::default(), 0_u64);
                    for (index, row) in table.rows().enumerate() {
                        if index % BLOCK == 0 {
                            check(cancelled)?;
                        }
                        let Some(value) = source.get(row) else {
                            continue;
                        };
                        sum.add(value);
                        if !sum.partial.is_finite() {
                            return Err(overflow());
                        }
                        n += 1;
                    }
                    let rows = table.count() as u64;
                    let missing = rows - n;
                    if n == 0 {
                        return Err(diagnostic(
                            "NO_VALID_VALUES",
                            Some(id),
                            Some("column"),
                            json!({"rows":rows,"missing":missing}),
                        ));
                    }
                    let sum = sum.total();
                    if !sum.is_finite() {
                        return Err(overflow());
                    }
                    Step::Mean {
                        id: id.clone(),
                        n,
                        missing,
                        sum,
                        value: sum / n as f64,
                    }
                }
            });
            if let Operation::Derive {
                keep: Some(keep),
                name,
                ..
            } = operation
            {
                let mut output = Vec::with_capacity(keep.len() + 1);
                for col in keep.iter().chain([name]) {
                    output.push(
                        table
                            .columns
                            .iter()
                            .find(|(n, _)| n == col)
                            .unwrap()
                            .clone(),
                    );
                }
                table.columns = output;
            }
            if matches!(steps.last(), Some(Step::Model { .. })) {
                let prefix = plan[..steps.len()].iter().copied().cloned().collect();
                self.last_model = Some((prefix, table.clone(), steps.clone()));
            }
        }
        check(cancelled)?;
        Ok((table, steps))
    }

    fn evaluate(
        &mut self,
        request: &Request,
        page: Option<(u64, u16)>,
        export: Option<&Path>,
        cancelled: &AtomicBool,
    ) -> Result<EventKind> {
        let plan = self.plan(request)?;
        if let Some((_, limit)) = page
            && (!(1..=200).contains(&limit)
                || matches!(
                    plan.last().unwrap().operation,
                    Operation::Survival { .. }
                        | Operation::Test { .. }
                        | Operation::Pair { .. }
                        | Operation::Mean { .. }
                        | Operation::Summary { .. }
                ))
        {
            return Err(diagnostic(
                "TYPE_MISMATCH",
                Some(&request.target),
                Some("target"),
                json!({}),
            ));
        }
        let (table, steps) = self.materialize(&plan, cancelled)?;
        if let Some(path) = export {
            return Self::write_file(&table, path, None, steps.last(), cancelled);
        }
        if let Some((offset, limit)) = page {
            let rows = table
                .rows()
                .skip(usize::try_from(offset).unwrap_or(usize::MAX))
                .take(usize::from(limit))
                .map(|row| Row {
                    id: row as u64 + 1,
                    cells: table
                        .columns
                        .iter()
                        .map(|(_, data)| data.get(row))
                        .collect(),
                })
                .collect();
            return Ok(EventKind::Page(Page {
                categories: table
                    .columns
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (_, d))| d.labels.clone().map(|l| (i, l)))
                    .collect(),
                revision: request.revision,
                node: request.target.clone(),
                total: table.count() as u64,
                columns: table.columns.iter().map(|(name, _)| name.clone()).collect(),
                rows,
            }));
        }
        Ok(EventKind::Completed(Completed {
            version: VERSION,
            revision: request.revision,
            target: request.target.clone(),
            status: OkStatus::Ok,
            steps,
        }))
    }

    fn plan<'a>(&self, request: &'a Request) -> Result<Vec<&'a Node>> {
        if request.version != VERSION {
            return Err(diagnostic(
                "VERSION_UNSUPPORTED",
                None,
                Some("version"),
                json!({"received":request.version}),
            ));
        }
        if request.nodes.len() > 1024 {
            return Err(diagnostic("RESOURCE_LIMIT", None, Some("nodes"), json!({})));
        }
        let mut nodes = HashMap::new();
        for node in &request.nodes {
            if node.id.is_empty() || nodes.insert(node.id.as_str(), node).is_some() {
                return Err(diagnostic(
                    "INVALID_GRAPH",
                    Some(&node.id),
                    Some("id"),
                    json!({}),
                ));
            }
        }
        let mut schemas = HashMap::<&str, Option<HashSet<&str>>>::new();
        for start in nodes.keys().copied() {
            let mut chain = Vec::new();
            let mut seen = HashSet::new();
            let mut current = start;
            while !schemas.contains_key(current) {
                if !seen.insert(current) {
                    return Err(diagnostic("CYCLE", Some(current), Some("input"), json!({})));
                }
                let node = nodes.get(current).ok_or_else(|| {
                    diagnostic(
                        "INVALID_GRAPH",
                        chain.last().map(|n: &&Node| n.id.as_str()),
                        Some("input"),
                        json!({}),
                    )
                })?;
                chain.push(*node);
                let Some(input) = parent(&node.operation) else {
                    break;
                };
                current = input;
            }
            for node in chain.into_iter().rev() {
                let error = |code, field| diagnostic(code, Some(&node.id), Some(field), json!({}));
                let schema = match &node.operation {
                    Operation::Source { dataset } => {
                        let table = self
                            .tables
                            .get(dataset)
                            .ok_or_else(|| error("SOURCE_UNAVAILABLE", "dataset"))?;
                        Some(
                            table
                                .columns
                                .iter()
                                .map(|(name, _)| name.as_str())
                                .collect(),
                        )
                    }
                    op => {
                        let columns = schemas[parent(op).unwrap()]
                            .as_ref()
                            .ok_or_else(|| error("TYPE_MISMATCH", "input"))?;
                        match op {
                            Operation::Derive { expr, .. } | Operation::Filter { expr, .. } => {
                                if conditions(expr).is_empty()
                                    || matches!(expr, Expression::All { .. })
                                        && !matches!(op, Operation::Filter { .. })
                                {
                                    return Err(error("INVALID_PARAMETER", "expr"));
                                }
                                for expr in conditions(expr) {
                                    if matches!(expr, Expression::All { .. }) {
                                        return Err(error("INVALID_PARAMETER", "expr"));
                                    }
                                    if let Expression::Fit {
                                        link,
                                        inputs,
                                        target,
                                        operator,
                                    } = expr
                                    {
                                        if !operator.is_model()
                                            || inputs.is_empty()
                                            || (inputs.len() > 12
                                                && !matches!(
                                                    operator,
                                                    Arithmetic::Linear | Arithmetic::Ridge { .. }
                                                ))
                                            || inputs.contains(target)
                                            || inputs.iter().collect::<HashSet<_>>().len()
                                                != inputs.len()
                                        {
                                            return Err(error("MODEL_COLUMNS", "expr"));
                                        }
                                        if !columns.contains(target.as_str())
                                            || inputs
                                                .iter()
                                                .skip(usize::from(link.is_some()))
                                                .any(|name| !columns.contains(name.as_str()))
                                        {
                                            return Err(error("UNKNOWN_COLUMN", "expr"));
                                        }
                                    }
                                    let arithmetic = matches!(
                                        expr,
                                        Expression::Mul { .. }
                                            | Expression::Arithmetic { .. }
                                            | Expression::Fit { .. }
                                    );
                                    if arithmetic != matches!(op, Operation::Derive { .. }) {
                                        return Err(error("TYPE_MISMATCH", "expr"));
                                    }
                                    for operand in expression_operands(expr).into_iter().flatten() {
                                        match operand {
                                            Operand::Column { column }
                                                if !columns.contains(column.as_str()) =>
                                            {
                                                return Err(error("UNKNOWN_COLUMN", "expr"));
                                            }
                                            Operand::Number { number } if !number.is_finite() => {
                                                return Err(error("TYPE_MISMATCH", "expr"));
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                            Operation::Join { .. } => {}
                            Operation::Rename { names, .. } => {
                                if names.iter().any(|(old, new)| {
                                    !columns.contains(old.as_str()) || new.trim().is_empty()
                                }) {
                                    return Err(error("UNKNOWN_COLUMN", "names"));
                                }
                            }
                            Operation::Summary {
                                statistic, column, ..
                            } => {
                                if !columns.contains(column.as_str()) {
                                    return Err(error("UNKNOWN_COLUMN", "column"));
                                }
                                if let Statistic::Percentile { percent } = statistic
                                    && !(0.0..=100.0).contains(percent)
                                {
                                    return Err(error("INVALID_PARAMETER", "percent"));
                                }
                            }
                            Operation::Mean { column, .. }
                                if !columns.contains(column.as_str()) =>
                            {
                                return Err(error("UNKNOWN_COLUMN", "column"));
                            }
                            _ => {}
                        }
                        match op {
                            Operation::Survival { spec, .. } => {
                                let names = spec.columns();
                                if names.iter().any(|name| !columns.contains(*name))
                                    || names.iter().collect::<HashSet<_>>().len() != names.len()
                                {
                                    return Err(error("UNKNOWN_COLUMN", "column"));
                                }
                                None
                            }
                            Operation::Test { test, .. } => {
                                if !columns.contains(test.x.as_str())
                                    || (!test.kind.single() && !columns.contains(test.y.as_str()))
                                {
                                    return Err(error("UNKNOWN_COLUMN", "column"));
                                }
                                None
                            }
                            Operation::Pair { x, y, .. } => {
                                if !columns.contains(x.as_str()) || !columns.contains(y.as_str()) {
                                    return Err(error("UNKNOWN_COLUMN", "column"));
                                }
                                None
                            }
                            Operation::Shape {
                                kind,
                                columns: chosen,
                                ..
                            } => {
                                if (chosen.is_empty() && *kind != Shape::Assemble)
                                    || (*kind != Shape::Assemble && chosen.len() > columns.len())
                                    || chosen.iter().collect::<HashSet<_>>().len() != chosen.len()
                                {
                                    return Err(error("INVALID_PARAMETER", "columns"));
                                }
                                let mut original = None;
                                if *kind == Shape::Assemble {
                                    let mut cursor = node;
                                    while let Some(input) = parent(&cursor.operation) {
                                        cursor = nodes[input];
                                        match cursor.operation {
                                            Operation::Shape {
                                                kind: Shape::Long, ..
                                            } => break,
                                            Operation::Source { .. } => {
                                                original = schemas[input].as_ref();
                                                break;
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                if chosen.iter().any(|c| {
                                    !columns.contains(c.as_str())
                                        && !original.is_some_and(|s| s.contains(c.as_str()))
                                }) {
                                    return Err(error("UNKNOWN_COLUMN", "columns"));
                                }
                                let output = kind.output(columns.iter().copied(), chosen);
                                let schema: HashSet<_> = output.iter().copied().collect();
                                if schema.len() != output.len() {
                                    return Err(error("DUPLICATE_COLUMN", "columns"));
                                }
                                Some(schema)
                            }
                            Operation::Rename { names, .. } => {
                                let renamed: HashSet<_> = columns
                                    .iter()
                                    .map(|n| names.get(*n).map_or(*n, String::as_str))
                                    .collect();
                                if renamed.len() != columns.len() {
                                    return Err(error("DUPLICATE_COLUMN", "names"));
                                }
                                Some(renamed)
                            }
                            Operation::Join { name, .. } => {
                                let mut schema = columns.clone();
                                if name.trim().is_empty() || !schema.insert(name) {
                                    return Err(error("DUPLICATE_COLUMN", "name"));
                                }
                                Some(schema)
                            }
                            Operation::Derive {
                                name, expr, keep, ..
                            } => {
                                if name.trim().is_empty() {
                                    return Err(error("INVALID_GRAPH", "name"));
                                }
                                let mut columns = columns.clone();
                                if let Expression::Fit {
                                    link: Some(_),
                                    inputs,
                                    ..
                                } = expr
                                    && (inputs[0].trim().is_empty() || !columns.insert(&inputs[0]))
                                {
                                    return Err(error("DUPLICATE_COLUMN", "inputs"));
                                }
                                if !columns.insert(name) {
                                    return Err(error("DUPLICATE_COLUMN", "name"));
                                }
                                if let Some(keys) = keep {
                                    let mut out = HashSet::from([name.as_str()]);
                                    for k in keys {
                                        if !columns.contains(k.as_str()) || !out.insert(k.as_str())
                                        {
                                            return Err(error("INVALID_PARAMETER", "keep"));
                                        }
                                    }
                                    columns = out;
                                }
                                Some(columns)
                            }
                            Operation::Mean { .. } | Operation::Summary { .. } => None,
                            _ => Some(columns.clone()),
                        }
                    }
                };
                schemas.insert(&node.id, schema);
            }
        }
        let mut current = nodes
            .get(request.target.as_str())
            .ok_or_else(|| diagnostic("INVALID_GRAPH", None, Some("target"), json!({})))?;
        let mut plan = vec![*current];
        while let Some(input) = parent(&current.operation) {
            current = &nodes[input];
            plan.push(*current);
        }
        plan.reverse();
        Ok(plan)
    }
}

fn parent(op: &Operation) -> Option<&str> {
    match op {
        Operation::Source { .. } => None,
        Operation::Survival { input, .. }
        | Operation::Test { input, .. }
        | Operation::Pair { input, .. }
        | Operation::Join { input, .. }
        | Operation::Rename { input, .. }
        | Operation::Shape { input, .. }
        | Operation::Derive { input, .. }
        | Operation::Filter { input, .. }
        | Operation::Mean { input, .. }
        | Operation::Summary { input, .. } => Some(input),
    }
}

fn conditions(expr: &Expression) -> &[Expression] {
    match expr {
        Expression::All { conditions } => conditions,
        _ => std::slice::from_ref(expr),
    }
}

fn expression_operands(expr: &Expression) -> [Option<&Operand>; 3] {
    match expr {
        Expression::All { .. } | Expression::Fit { .. } => [None; 3],
        Expression::Mul { left, right }
        | Expression::Ge { left, right }
        | Expression::Arithmetic { left, right, .. }
        | Expression::Compare { left, right, .. } => [Some(left), Some(right), None],
        Expression::Between {
            value,
            lower,
            upper,
        } => [Some(value), Some(lower), Some(upper)],
        Expression::TextEquals { value, .. }
        | Expression::IsPresent { value }
        | Expression::IsMissing { value } => [Some(value), None, None],
    }
}

fn compile<'a>(
    expr: &'a Expression,
    table: &'a Table,
) -> impl Fn(usize) -> std::result::Result<Option<f64>, &'static str> + Copy + 'a {
    let label_code = if let Expression::TextEquals {
        value: Operand::Column { column },
        label,
    } = expr
    {
        table
            .column(column)
            .labels
            .as_ref()
            .and_then(|labels| labels.iter().position(|s| s == label))
            .map(|i| i as f64)
    } else {
        None
    };
    let readers = expression_operands(expr).map(|operand| {
        let (column, number) = match operand {
            Some(Operand::Column { column }) => (Some(table.column(column)), None),
            Some(Operand::Number { number }) => (None, Some(*number)),
            None => (None, None),
        };
        move |row| column.map_or(number, |data| data.get(row))
    });
    move |row| {
        let [left, right, upper] = readers.map(|read| read(row));
        let boolean = |value| f64::from(u8::from(value));
        if matches!(expr, Expression::TextEquals { .. }) {
            return Ok(left.map(|v| boolean(Some(v) == label_code)));
        }
        let condicion = match expr {
            Expression::IsMissing { .. } => Some(Condicion::Ausente),
            Expression::IsPresent { .. } => Some(Condicion::Presente),
            Expression::Compare { operator, .. } => {
                right.map(|r| Condicion::Comparar(*operator, r))
            }
            Expression::Ge { .. } => right.map(|r| Condicion::Comparar(Comparison::Ge, r)),
            Expression::Between { .. } => right.zip(upper).map(|(a, b)| Condicion::Entre(a, b)),
            _ => None,
        };
        if let Some(c) = condicion {
            return Ok(c.evaluar(left).map(boolean));
        }
        let right = match expr {
            Expression::Arithmetic { operator, .. } if operator.is_unary() => Some(0.0),
            _ => right,
        };
        let (Some(left), Some(right)) = (left, right) else {
            return Ok(None);
        };
        let value = match expr {
            Expression::TextEquals { .. } | Expression::All { .. } | Expression::Fit { .. } => {
                return Err("TYPE_MISMATCH");
            }
            Expression::Mul { .. } => left * right,

            Expression::Arithmetic { operator, .. } => match operator {
                Arithmetic::Add => left + right,
                Arithmetic::Subtract => left - right,
                Arithmetic::Multiply => left * right,
                Arithmetic::Divide if right == 0.0 => return Err("DIVISION_BY_ZERO"),
                Arithmetic::Divide => left / right,
                Arithmetic::Standardize | Arithmetic::Rank | Arithmetic::MovingAverage { .. } => {
                    return Err("TYPE_MISMATCH");
                }
                Arithmetic::Square => left * left,
                Arithmetic::Abs => left.abs(),
                Arithmetic::Sqrt if left >= 0.0 => left.sqrt(),
                Arithmetic::Log if left > 0.0 => left.ln(),
                Arithmetic::Sqrt | Arithmetic::Log => return Err("DOMAIN_ERROR"),
                Arithmetic::Multinomial
                | Arithmetic::Ridge { .. }
                | Arithmetic::Neighbors { .. }
                | Arithmetic::Linear
                | Arithmetic::Neural { .. }
                | Arithmetic::Logistic { .. }
                | Arithmetic::Deep { .. } => return Err("TYPE_MISMATCH"),
            },
            Expression::Compare { .. }
            | Expression::Between { .. }
            | Expression::Ge { .. }
            | Expression::IsPresent { .. }
            | Expression::IsMissing { .. } => return Ok(None),
        };
        Ok(Some(value))
    }
}

fn summarize(
    table: &Table,
    id: &str,
    column: &str,
    statistic: Statistic,
    cancelled: &AtomicBool,
) -> Result<Step> {
    use Statistic::*;
    let data = table.column(column);
    let mut n = 0;
    let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut sum, mut mean, mut m2) = (Compensated::default(), 0.0, 0.0);
    let mut values = Vec::new();
    let overflow = || diagnostic("NUMERIC_OVERFLOW", Some(id), Some("column"), json!({}));
    for (index, row) in table.rows().enumerate() {
        if index % BLOCK == 0 {
            check(cancelled)?;
        }
        let Some(value) = data.get(row) else {
            continue;
        };
        n += 1;
        match statistic {
            Sum => sum.add(value),
            Min | Max | Range => {
                min = min.min(value);
                max = max.max(value);
            }
            Variance { .. } | StandardDeviation { .. } => {
                let delta = value - mean;
                mean += delta / n as f64;
                m2 += delta * (value - mean);
            }
            Median | Quartiles | Percentile { .. } | Iqr => values.push(value),
            CountValid | CountMissing => {}
        }
    }
    let missing = table.count() as u64 - n;
    if n == 0 && !matches!(statistic, CountValid | CountMissing) {
        return Err(diagnostic(
            "NO_VALID_VALUES",
            Some(id),
            Some("column"),
            json!({"rows":table.count(),"missing":missing}),
        ));
    }
    let scalar = |value: f64, explanation| {
        if value.is_finite() {
            Ok((SummaryOutput::Scalar { value }, explanation))
        } else {
            Err(overflow())
        }
    };
    let (output, explanation) = match statistic {
        CountValid | CountMissing => (
            SummaryOutput::Count {
                value: if statistic == CountValid { n } else { missing },
            },
            Explanation::Count,
        ),
        Sum => scalar(sum.total(), Explanation::CompensatedSum)?,
        Min | Max | Range => scalar(
            match statistic {
                Min => min,
                Max => max,
                _ => max - min,
            },
            Explanation::Extremes { min, max },
        )?,
        Variance { population } | StandardDeviation { population } => {
            let denominator = n - u64::from(!population);
            if denominator == 0 {
                return Err(diagnostic(
                    "INSUFFICIENT_VALUES",
                    Some(id),
                    Some("column"),
                    json!({"n":n,"required":2}),
                ));
            }
            if !mean.is_finite() || !m2.is_finite() {
                return Err(overflow());
            }
            let variance = m2.max(0.0) / denominator as f64;
            let value = if matches!(statistic, StandardDeviation { .. }) {
                variance.sqrt()
            } else {
                variance
            };
            scalar(value, Explanation::Moments { mean, denominator })?
        }
        Median | Quartiles | Percentile { .. } | Iqr => {
            let probabilities: &[f64] = match statistic {
                Quartiles => &[0.25, 0.5, 0.75],
                Iqr => &[0.25, 0.75],
                Percentile { percent } => &[percent / 100.0],
                _ => &[0.5],
            };
            let mut points = Vec::new();
            let mut estimates = Vec::new();
            for p in probabilities {
                check(cancelled)?;
                let position = (values.len() - 1) as f64 * p;
                let lower = position.floor() as usize;
                let upper = position.ceil() as usize;
                let (_, &mut lower_value, tail) =
                    values.select_nth_unstable_by(lower, f64::total_cmp);
                let upper_value = if lower == upper {
                    lower_value
                } else {
                    tail.iter().copied().min_by(f64::total_cmp).unwrap()
                };
                let weight = position.fract();
                let estimate = if lower_value == upper_value {
                    lower_value
                } else {
                    lower_value * (1.0 - weight) + upper_value * weight
                };
                estimates.push(estimate);
                points.push(OrderPoint {
                    lower_position: lower as u64 + 1,
                    upper_position: upper as u64 + 1,
                    lower_value,
                    upper_value,
                    weight,
                });
            }
            let explanation = Explanation::Type7 { points };
            match estimates[..] {
                [q1, median, q3] => (SummaryOutput::Quartiles { q1, median, q3 }, explanation),
                [q1, q3] => scalar(q3 - q1, explanation)?,
                [value] => scalar(value, explanation)?,
                _ => unreachable!(),
            }
        }
    };
    Ok(Step::Summary {
        id: id.into(),
        n,
        missing,
        statistic,
        output,
        explanation,
    })
}
mod models;
mod transform;

fn reshape(
    t: &mut Table,
    id: &str,
    kind: Shape,
    chosen: &[String],
    cancel: &AtomicBool,
) -> Result<()> {
    let source = |name: &str| t.columns.iter().find(|(k, _)| k == name).unwrap().clone();
    let cols: Vec<_> = chosen.iter().map(|name| source(name)).collect();
    match kind {
        Shape::Select | Shape::Assemble => t.columns = cols,
        Shape::Long => {
            let names = kind.output(t.columns.iter().map(|(n, _)| n.as_str()), chosen);
            let len = t
                .count()
                .checked_mul(chosen.len())
                .filter(|n| *n <= MAX_CELLS / names.len())
                .ok_or_else(|| diagnostic("RESOURCE_LIMIT", Some(id), None, json!({})))?;
            let keep: Vec<_> = names[..names.len() - 2]
                .iter()
                .map(|n| t.column(n))
                .collect();
            let mut out: Vec<_> = names.iter().map(|_| Data::default()).collect();
            for (dst, src) in out.iter_mut().zip(&keep) {
                dst.labels = src.labels.clone();
            }
            for (i, row) in t.rows().enumerate() {
                if i % BLOCK == 0 {
                    check(cancel)?;
                }
                for (j, (_, c)) in cols.iter().enumerate() {
                    for (dst, src) in out.iter_mut().zip(&keep) {
                        dst.push(src.get(row));
                    }
                    out[keep.len()].push(Some((j + 1) as f64));
                    out[keep.len() + 1].push(c.get(row));
                }
            }
            *t = Table {
                len,
                selected: None,
                columns: names
                    .into_iter()
                    .zip(out)
                    .map(|(k, c)| (k.to_owned(), Arc::new(c)))
                    .collect(),
            };
        }
        Shape::Sort => {
            let mut rows: Vec<_> = t.rows().collect();
            rows.sort_by(|&a, &b| {
                cols.iter()
                    .map(|(_, c)| match (c.get(a), c.get(b)) {
                        (Some(x), Some(y)) => match &c.labels {
                            Some(labels) => labels[x as usize].cmp(&labels[y as usize]),
                            None => x.partial_cmp(&y).unwrap(),
                        },
                        (x, y) => y.is_some().cmp(&x.is_some()),
                    })
                    .find(|o| !o.is_eq())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            check(cancel)?;
            t.selected = Some(Arc::new(rows));
        }
        Shape::Complete | Shape::Distinct => {
            let mut seen = HashSet::new();
            let mut rows = Vec::new();
            for (i, row) in t.rows().enumerate() {
                if i % BLOCK == 0 {
                    check(cancel)?;
                }
                let keep = if kind == Shape::Complete {
                    cols.iter().all(|(_, c)| c.get(row).is_some())
                } else {
                    seen.insert(
                        cols.iter()
                            .map(|(_, c)| c.get(row).map(|x| if x == 0. { 0 } else { x.to_bits() }))
                            .collect::<Vec<_>>(),
                    )
                };
                if keep {
                    rows.push(row);
                }
            }
            t.selected = Some(Arc::new(rows));
        }
    }
    Ok(())
}

// Neumaier summation keeps small contributions when large terms cancel.
#[derive(Default)]
struct Compensated {
    partial: f64,
    correction: f64,
}
impl Compensated {
    fn add(&mut self, value: f64) {
        let sum = self.partial;
        let next = sum + value;
        self.correction += if sum.abs() >= value.abs() {
            (sum - next) + value
        } else {
            (value - next) + sum
        };
        self.partial = next;
    }
    fn total(self) -> f64 {
        self.partial + self.correction
    }
}

fn pair(
    t: &Table,
    id: &str,
    x: &str,
    y: &str,
    correlation: bool,
    cancel: &AtomicBool,
) -> Result<Step> {
    let (a, b) = (t.column(x), t.column(y));
    let pairs = || {
        t.rows().enumerate().filter_map(|(i, row)| {
            if i % BLOCK == 0
                && let Err(e) = check(cancel)
            {
                return Some(Err(e));
            }
            Some(Ok((a.get(row)?, b.get(row)?)))
        })
    };
    let (mut sx, mut sy) = (Compensated::default(), Compensated::default());
    let mut n = 0u64;
    let mut first = None;
    let (mut varies_x, mut varies_y) = (false, false);
    for pair in pairs() {
        let (x, y) = pair?;
        let (x0, y0) = *first.get_or_insert((x, y));
        varies_x |= x != x0;
        varies_y |= y != y0;
        sx.add(x);
        sy.add(y);
        n += 1;
    }
    if n < 2 {
        return Err(diagnostic(
            "INSUFFICIENT_VALUES",
            Some(id),
            Some("column"),
            json!({"n":n,"required":2}),
        ));
    }
    // A constant such as 0.1 need not equal its rounded sum divided by n.
    let (mx, my) = (sx.total() / n as f64, sy.total() / n as f64);
    let (mut xx, mut yy, mut xy) = (
        Compensated::default(),
        Compensated::default(),
        Compensated::default(),
    );
    for pair in pairs() {
        let (x, y) = pair?;
        let (dx, dy) = (x - mx, y - my);
        xy.add(dx * dy);
        if correlation {
            xx.add(dx * dx);
            yy.add(dy * dy);
        }
    }
    let (xx, yy, xy) = (xx.total(), yy.total(), xy.total());
    let value = if correlation {
        if !varies_x || !varies_y || xx <= 0. || yy <= 0. {
            return Err(diagnostic(
                "ZERO_VARIANCE",
                Some(id),
                Some("column"),
                json!({}),
            ));
        }
        if !xx.is_finite() || !yy.is_finite() {
            return Err(diagnostic("NUMERIC_OVERFLOW", Some(id), None, json!({})));
        }
        xy / xx.sqrt() / yy.sqrt()
    } else if !varies_x || !varies_y {
        0.0
    } else {
        xy / (n - 1) as f64
    };
    if !value.is_finite() {
        return Err(diagnostic("NUMERIC_OVERFLOW", Some(id), None, json!({})));
    }
    Ok(Step::Pair {
        id: id.to_owned(),
        n,
        missing: t.count() as u64 - n,
        value: if correlation {
            value.clamp(-1., 1.)
        } else {
            value
        },
        correlation,
    })
}

// Join by key, retaining the target's row indices and order for predictions and export.
fn align(
    left: &mut Table,
    right: &Table,
    link: &PredictorLink,
    alias: &str,
    id: &str,
    cancelled: &AtomicBool,
) -> Result<()> {
    let error = |code| diagnostic(code, Some(id), None, json!({"key":link.key}));
    let column = |table: &Table, name: &str| {
        table
            .columns
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d.clone())
            .ok_or_else(|| error("UNKNOWN_COLUMN"))
    };
    let x = column(right, &link.column)?;
    if link.key == SOURCE_ROW_KEY {
        if left.len != right.len || left.selected != right.selected || link.unit.is_some() {
            return Err(error("INVALID_PAIR_KEY"));
        }
        left.columns.push((alias.into(), x));
        return Ok(());
    }
    if link.key.is_empty() {
        return Err(error("INVALID_PAIR_KEY"));
    }
    let key = column(left, &link.key)?;
    let other = column(right, &link.key)?;
    if key.labels.is_some() || other.labels.is_some() {
        return Err(error("INVALID_PAIR_KEY"));
    }
    let visit =
        |table: &Table, k: &Data, add: &mut dyn FnMut(u64, usize) -> Result<()>| -> Result<()> {
            let unit = if let Some((name, label)) = &link.unit {
                if label.is_empty() {
                    return Err(error("CHOOSE_UNIT"));
                }
                let d = column(table, name)?;
                let code = d
                    .labels
                    .as_ref()
                    .and_then(|v| v.iter().position(|v| v == label))
                    .ok_or_else(|| error("CHOOSE_UNIT"))?;
                Some((d, code as f64))
            } else {
                None
            };

            for (i, row) in table.rows().enumerate() {
                if i % BLOCK == 0 {
                    check(cancelled)?
                }
                if unit.as_ref().is_some_and(|(d, c)| d.get(row) != Some(*c)) {
                    continue;
                }
                if let Some(v) = k.get(row) {
                    add(if v == 0. { 0 } else { v.to_bits() }, row)?;
                }
            }
            Ok(())
        };
    let mut index = HashMap::new();
    visit(right, &other, &mut |key, row| {
        if index.insert(key, row).is_some() {
            return Err(error("AMBIGUOUS_KEY"));
        }
        Ok(())
    })?;
    let mut seen = HashSet::new();
    let mut matched = Vec::new();
    let mut data = Data {
        values: vec![0.; left.len],
        valid: vec![false; left.len],
        missing: left.len as u64,
        labels: x.labels.clone(),
    };
    visit(left, &key, &mut |value, row| {
        if !seen.insert(value) {
            return Err(error("AMBIGUOUS_KEY"));
        }
        if let Some(&j) = index.get(&value) {
            matched.push(row);
            if let Some(v) = x.get(j) {
                data.values[row] = v;
                data.valid[row] = true;
                data.missing -= 1;
            }
        }
        Ok(())
    })?;
    if matched.is_empty() {
        return Err(error("NO_PAIRS"));
    }
    left.selected = Some(Arc::new(matched));
    left.columns.push((alias.into(), Arc::new(data)));
    Ok(())
}

#[test]
fn rejects_ambiguous_or_disjoint_keys() {
    let table = |values: Vec<f64>| {
        let len = values.len();
        let data = Arc::new(Data {
            values,
            valid: vec![true; len],
            ..Default::default()
        });
        Table {
            len,
            selected: None,
            columns: vec![("year".into(), data.clone()), ("x".into(), data)],
        }
    };
    let link = PredictorLink {
        branch: Request {
            version: VERSION,
            revision: 0,
            target: String::new(),
            nodes: vec![],
        },
        column: "x".into(),
        key: "year".into(),
        unit: None,
    };
    for (a, b, code) in [
        (vec![1., 1.], vec![1.], "AMBIGUOUS_KEY"),
        (vec![1.], vec![1., 1.], "AMBIGUOUS_KEY"),
        (vec![1.], vec![2.], "NO_PAIRS"),
    ] {
        let result = align(
            &mut table(a),
            &table(b),
            &link,
            "alias",
            "model",
            &AtomicBool::new(false),
        );
        assert!(matches!(result,Err(Failure::Diagnostic(d)) if d.code==code));
    }
}
