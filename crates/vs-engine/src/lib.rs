mod compute;
mod records;

use compute::Session;
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, TryRecvError},
    },
    thread,
};
use vs_contract::*;

const CAPACITY: usize = 8;
type Work = (JobId, Command, Arc<AtomicBool>);

pub struct LocalEngine {
    commands: mpsc::Sender<Work>,
    events: mpsc::Receiver<Event>,
    active: HashMap<JobId, Arc<AtomicBool>>,
}

impl LocalEngine {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> std::io::Result<Self> {
        let (commands, work) = mpsc::channel::<Work>();
        let (results, events) = mpsc::channel();
        thread::Builder::new()
            .name("vs-engine".into())
            .spawn(move || {
                let mut session = Session::default();
                for (job_id, command, cancelled) in work {
                    let kind = session.execute(command, &cancelled);
                    if results.send(Event { job_id, kind }).is_err() {
                        break;
                    }
                    wake();
                }
            })?;
        Ok(Self {
            commands,
            events,
            active: HashMap::new(),
        })
    }
}

impl Engine for LocalEngine {
    fn submit(&mut self, job_id: JobId, command: Command) -> Result<(), EngineError> {
        if self.active.contains_key(&job_id) {
            return Err(EngineError::DuplicateJob);
        }
        if self.active.len() == CAPACITY {
            return Err(EngineError::QueueFull);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        self.commands
            .send((job_id, command, cancelled.clone()))
            .map_err(|_| EngineError::Disconnected)?;
        self.active.insert(job_id, cancelled);
        Ok(())
    }

    fn cancel(&mut self, job_id: JobId) -> Result<(), EngineError> {
        if let Some(cancelled) = self.active.get(&job_id) {
            cancelled.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    fn try_recv(&mut self) -> Result<Option<Event>, EngineError> {
        match self.events.try_recv() {
            Ok(event) => {
                self.active.remove(&event.job_id);
                Ok(Some(event))
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(EngineError::Disconnected),
        }
    }
}

impl Drop for LocalEngine {
    fn drop(&mut self) {
        for cancelled in self.active.values() {
            cancelled.store(true, Ordering::Relaxed);
        }
    }
}
