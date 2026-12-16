use std::{
    thread,
    time::{Duration, Instant},
};
use vs_contract::{Command, Engine, EventKind};

pub fn run(engine: &mut dyn Engine, id: u64, command: Command) -> EventKind {
    engine.submit(id, command).unwrap();
    receive(engine, id)
}

pub fn receive(engine: &mut dyn Engine, id: u64) -> EventKind {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(event) = engine.try_recv().unwrap() {
            assert_eq!(event.job_id, id);
            return event.kind;
        }
        assert!(Instant::now() < deadline, "engine timeout for job {id}");
        thread::sleep(Duration::from_micros(100));
    }
}
