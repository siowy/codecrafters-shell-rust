use std::collections::HashMap;
use std::process::Child;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Done,
    Running,
}

impl Status {
    fn label(&self) -> &'static str {
        match self {
            Status::Done => "Done",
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
    reap_and_format(true)
}

fn reap_and_format(include_running: bool) -> String {
    let mut t = table().lock().unwrap();

    for job in t.jobs.values_mut() {
        if job.status == Status::Running {
            if let Ok(Some(_exit_status)) = job.child.try_wait() {
                job.status = Status::Done;
            }
        }
    }

    let mut ids: Vec<usize> = t.jobs.keys().copied().collect();
    ids.sort();

    let current: Option<usize> = ids.last().copied();
    let previous: Option<usize> = if ids.len() >= 2 { Some(ids[ids.len() - 2]) } else { None };

    let mut out = String::new();
    for &id in &ids {
        let job = &t.jobs[&id];
        
        if !include_running && job.status != Status::Done {
            continue;
        }

        let marker: &str = if Some(id) == current {
            "+"
        } else if Some(id) == previous {
            "-"
        } else {
            " "
        };
        
        let status_label = job.status.label();
        let command_display: String = match job.status {
            Status::Done => job.command.clone(),
            Status::Running => format!("{} &", job.command),
        };

        out.push_str(&format!(
            "[{}]{} {:<24}{}\n",
            job.id, marker, status_label, command_display
        ));
    }
    t.jobs.retain(|_, job| job.status != Status::Done);

    out
}

pub fn reap_completed() -> String {
    reap_and_format(false)
}
