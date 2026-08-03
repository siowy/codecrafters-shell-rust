use std::collections::HashMap;
use std::process::Child;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Running,
}

impl Status {
    fn label(&self) -> &'static str {
        match self {
            Status::Running => "Running",
        }
    }
}

pub struct Job {
    pub id: usize,
    pub pid: u32,
    pub command: String,
    pub status: Status,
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
    t.jobs.insert(id, Job { id, pid, command, status: Status::Running, child });
    (id, pid)
}

pub fn list_jobs() -> String {
    let t = table().lock().unwrap();

    let mut ids: Vec<&usize> = t.jobs.keys().collect();
    ids.sort();

    let max_id: Option<usize> = ids.iter().copied().max().copied();

    let mut out = String::new();
    for id in ids {
        let job = &t.jobs[id];
        let marker = if Some(*id) == max_id { "+" } else { "-" };
        let status_label = job.status.label();
        out.push_str(&format!(
            "[{}]{} {:<24}{}\n",
            job.id, marker, status_label, job.command
        ));
    }
    out
}
