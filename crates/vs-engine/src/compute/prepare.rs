use super::*;
use std::borrow::Cow;

fn error(code: &str) -> Failure {
    diagnostic(code, None, None, json!({}))
}
fn column<'a>(table: &'a Table, name: &str) -> Result<&'a Data> {
    table
        .columns
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, c)| c.as_ref())
        .ok_or_else(|| error("UNKNOWN_COLUMN"))
}
fn key(data: &Data, row: usize) -> Option<Cow<'_, str>> {
    let v = data.get(row)?;
    if let Some(labels) = &data.labels {
        let s = labels[v as usize].as_str();
        (!s.trim().is_empty()).then_some(Cow::Borrowed(s))
    } else {
        Some(Cow::Owned(if v == 0. { "0".into() } else { v.to_string() }))
    }
}
fn take(
    data: &Data,
    indices: impl Iterator<Item = Option<usize>>,
    cancel: &AtomicBool,
) -> Result<Arc<Data>> {
    let mut out = Data {
        labels: data.labels.clone(),
        ..Default::default()
    };
    for (i, index) in indices.enumerate() {
        if i % BLOCK == 0 {
            check(cancel)?
        }
        out.push(index.and_then(|j| data.get(j)))
    }
    Ok(Arc::new(out))
}
impl Session {
    pub(super) fn prepare(
        &mut self,
        id: &str,
        path: &Path,
        op: &Preparation,
        cancel: &AtomicBool,
    ) -> Result<Imported> {
        let table = |id: &str| {
            self.tables
                .get(id)
                .ok_or_else(|| error("SOURCE_UNAVAILABLE"))
        };
        let left = table(id)?;
        let mut columns = left.columns.clone();
        let capacity = |width: usize| {
            if width > 1024 {
                0
            } else {
                (MAX_CELLS - self.cells) / width
            }
        };
        let rows = match op {
            Preparation::Numeric {
                column: name,
                name: target,
                comma,
                fixes,
                missing,
            } => {
                if target.trim().is_empty() || columns.iter().any(|(n, _)| n == target) {
                    return Err(error("DUPLICATE_COLUMN"));
                }
                if left.len > capacity(columns.len() + 1) {
                    return Err(error("RESOURCE_LIMIT"));
                }
                let data = column(left, name)?;
                let labels = data.labels.as_ref().ok_or_else(|| error("NON_NUMERIC"))?;
                let mut out = Data::default();
                for i in left.rows() {
                    if i % BLOCK == 0 {
                        check(cancel)?
                    }
                    let value = if let Some(code) = data.get(i) {
                        let s = &labels[code as usize];
                        let v = parse_decimal(s, *comma)
                            .or_else(|| fixes.get(s).copied().filter(|n| n.is_finite()));
                        if v.is_none() && !*missing {
                            return Err(error("UNCORRECTED"));
                        }
                        v
                    } else {
                        None
                    };
                    out.push(value);
                }
                columns.push((target.clone(), Arc::new(out)));
                left.len
            }
            Preparation::Match {
                right,
                left_key,
                right_key,
                only_matches,
                expand,
            } => {
                let other = table(right)?;
                let a = column(left, left_key)?;
                let b = column(other, right_key)?;
                let limit = capacity(columns.len() + other.columns.len());
                // Linked lists preserve the order of repeated keys without a Vec per ID.
                let mut index = HashMap::new();
                let mut next = vec![None; other.len];
                for j in (0..other.len).rev() {
                    if j % BLOCK == 0 {
                        check(cancel)?
                    }
                    if let Some(k) = key(b, j) {
                        next[j] = index.insert(k, j)
                    }
                }
                let mut pairs = Vec::new();
                let mut matched = 0;
                for i in left.rows() {
                    if i % BLOCK == 0 {
                        check(cancel)?
                    }
                    let mut j = key(a, i).and_then(|k| index.get(&k).copied());
                    if j.is_none() && *only_matches {
                        continue;
                    }
                    loop {
                        if pairs.len() >= limit {
                            return Err(error("RESOURCE_LIMIT"));
                        }
                        if pairs.len() % BLOCK == 0 {
                            check(cancel)?
                        }
                        pairs.push((i, j));
                        let Some(row) = j else { break };
                        matched += 1;
                        j = next[row];
                        if j.is_none() {
                            break;
                        }
                        if !expand {
                            return Err(error("MATCH_DUPLICATE"));
                        }
                    }
                }
                if matched == 0 {
                    return Err(error("NO_MATCHES"));
                }
                if pairs.len() != left.len || pairs.iter().enumerate().any(|(i, p)| p.0 != i) {
                    for (_, data) in &mut columns {
                        *data = take(data, pairs.iter().map(|p| Some(p.0)), cancel)?;
                    }
                }
                let mut names: HashSet<_> = columns.iter().map(|(n, _)| n.clone()).collect();
                let mut unique = |base: &str| {
                    let mut n = base.to_owned();
                    let mut i = 2;
                    while !names.insert(n.clone()) {
                        n = format!("{base}_{i}");
                        i += 1
                    }
                    n
                };
                for (name, data) in &other.columns {
                    if name == right_key {
                        continue;
                    }
                    columns.push((unique(name), take(data, pairs.iter().map(|p| p.1), cancel)?));
                }
                let mut flag = Data::default();
                for pair in &pairs {
                    flag.push(Some(f64::from(pair.1.is_some())))
                }
                columns.push((unique("match_id"), Arc::new(flag)));
                pairs.len()
            }
        };
        check(cancel)?;
        Ok(self.register(path, None, rows, columns))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source(s: &mut Session, csv: &str) -> String {
        s.read_table(
            Path::new("x.csv"),
            std::io::Cursor::new(csv.as_bytes()),
            None,
            &AtomicBool::new(false),
        )
        .unwrap()
        .dataset
    }
    #[test]
    fn match_keys() {
        let s = &mut Session::default();
        let a = source(s, "id,z\n1,0\n001,3\n,4\n2,5\n");
        let b = source(s, "key,z\n001,7\n,8\n001,9\n1,6\n");
        let op = |only_matches, expand| Preparation::Match {
            right: b.clone(),
            left_key: "id".into(),
            right_key: "key".into(),
            only_matches,
            expand,
        };
        let p = Path::new("result.csv");
        let cancel = &AtomicBool::new(false);
        assert!(
            matches!(s.prepare(&a,p,&op(false,false),cancel),Err(Failure::Diagnostic(d)) if d.code=="MATCH_DUPLICATE")
        );
        for inner in [true, false] {
            let result = s.prepare(&a, p, &op(inner, true), cancel).unwrap();
            let table = &s.tables[&result.dataset];
            assert_eq!(table.len, if inner { 3 } else { 5 });
            for (i, (z, extra)) in [
                (0., Some(6.)),
                (3., Some(7.)),
                (3., Some(9.)),
                (4., None),
                (5., None),
            ]
            .iter()
            .take(table.len)
            .enumerate()
            {
                assert_eq!(column(table, "z").unwrap().get(i), Some(*z));
                assert_eq!(column(table, "z_2").unwrap().get(i), *extra);
                assert_eq!(
                    column(table, "match_id").unwrap().get(i),
                    Some(f64::from(extra.is_some()))
                );
            }
        }
        assert_eq!(s.tables[&a].len, 4);
        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(matches!(
            s.prepare(&a, p, &op(false, true), cancel),
            Err(Failure::Cancelled)
        ));
    }
    #[test]
    fn repair() {
        let s = &mut Session::default();
        let a = source(s, "id,x\n1,\"1,5\"\n2,3O\n3,\n4,3O\n");
        let op = |missing, fix| Preparation::Numeric {
            column: "x".into(),
            name: "n".into(),
            comma: true,
            missing,
            fixes: if fix {
                [("3O".into(), 30.)].into()
            } else {
                Default::default()
            },
        };
        let p = Path::new("out.csv");
        let c = &AtomicBool::new(false);
        assert!(
            matches!(s.prepare(&a,p,&op(false,false),c),Err(Failure::Diagnostic(d)) if d.code=="UNCORRECTED")
        );
        for fix in [true, false] {
            let out = s.prepare(&a, p, &op(!fix, fix), c).unwrap();
            let data = column(&s.tables[&out.dataset], "n").unwrap();
            assert_eq!(data.get(0), Some(1.5));
            assert_eq!(data.get(1), fix.then_some(30.));
            assert_eq!(data.get(2), None);
            assert_eq!(data.get(3), fix.then_some(30.));
        }
    }
}
