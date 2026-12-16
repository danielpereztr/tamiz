use vs_contract::{Command, Engine, EngineError};

pub fn begin(engine: &mut dyn Engine) -> Result<(), EngineError> {
    engine.submit(
        1,
        Command::Import {
            path: "contract/scores.csv".into(),
        },
    )
}

fn main() {
    let _entry_point = begin;
}
