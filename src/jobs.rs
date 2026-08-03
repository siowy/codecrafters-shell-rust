use std::collections::HashMap;
use std::process::Child;
use std::sync::{Mutex, OnceLock};

pub struct Job {
    pub id: usize,
    pub pid: u32,
    pub command: String,
    pub child: Child,
}

struct JobTable {
    jobs: HashMap<usize, Job>,
    next_id: usize,
}

static JOB_TABLE: OnceLock<Mutex<JobTable>> = OnceLock::new();

fn table() -> &'static Mutex<JobTable> {
    JOB_TABLE.get_or_init(|| Mutex::new(JobTable { jobs: HashMap::new(), next_id: 1 }))
}

pub fn add_job(child: Child, command: String) -> (usize, u32) {
    let mut t = table().lock().unwrap();
    let id: usize = t.next_id;
    t.next_id += 1;
    let pid: u32 = child.id();
    t.jobs.insert(id, Job { id, pid, command, child });
    (id, pid)
}
