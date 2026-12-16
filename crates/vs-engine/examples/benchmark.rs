#[path = "../support/wait.rs"]
mod wait;

use std::{
    fs,
    io::{BufWriter, Write},
    sync::Arc,
    time::Instant,
};
use vs_contract::*;
use vs_engine::LocalEngine;

fn main() -> std::io::Result<()> {
    let directory = std::env::temp_dir().join(format!("vs-benchmark-{}", std::process::id()));
    fs::create_dir(&directory)?;
    for rows in [10_000, 100_000, 1_000_000] {
        let path = directory.join("scores.csv");
        let mut file = BufWriter::new(fs::File::create(&path)?);
        writeln!(file, "id,aciertos,b,c,d,e,f,g")?;
        let mut seed = 42_u64;
        for row in 0..rows {
            write!(file, "{row}")?;
            for _ in 0..7 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                let value = seed >> 32;
                if value.is_multiple_of(20) {
                    write!(file, ",")?;
                } else {
                    write!(file, ",{}", value % 1000)?;
                }
            }
            writeln!(file)?;
        }
        file.flush()?;
        let bytes = fs::metadata(&path)?.len();
        let mut imports = Vec::new();
        let mut evaluations = Vec::new();
        let mut request: Request =
            serde_json::from_str(include_str!("../../../contract/request.json")).unwrap();
        if std::env::args().nth(1).as_deref() == Some("median") {
            request.nodes.last_mut().unwrap().operation = Operation::Summary {
                input: "f".into(),
                column: "puntos".into(),
                statistic: Statistic::Median,
            };
        }
        for iteration in 0..33 {
            let mut engine = LocalEngine::new(Arc::new(|| {}))?;
            let start = Instant::now();
            assert!(matches!(
                wait::run(&mut engine, 1, Command::Import { path: path.clone() }),
                EventKind::Imported(_)
            ));
            let import = start.elapsed();
            let start = Instant::now();
            assert!(matches!(
                wait::run(&mut engine, 2, Command::Evaluate(request.clone())),
                EventKind::Completed(_)
            ));
            if iteration >= 3 {
                imports.push(import);
                evaluations.push(start.elapsed());
            }
        }
        fs::remove_file(path)?;
        imports.sort();
        evaluations.sort();
        println!(
            "{rows} filas, {bytes} bytes. Importación mediana/p95 {:?}/{:?}. Evaluación mediana/p95 {:?}/{:?}.",
            (imports[14] + imports[15]) / 2,
            imports[28],
            (evaluations[14] + evaluations[15]) / 2,
            evaluations[28]
        );
    }
    fs::remove_dir(directory)
}
