//! Reads music files in on a thread of its own (measuring a long MP3 means reading it through,
//! and copying an album takes a while), so that the window stays responsive. The window sends
//! tasks and takes the outcomes as they come, in order.

use crate::library::Track;
use crate::{probe, stations};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub enum Job {
    /// read a file in for a station, copying it into the library or not
    Add { copy: bool },
    /// measure a station's track again (recorded in the library as `file`)
    Recheck { file: String },
}

pub struct Task {
    /// the station's lasting id in the window, and its name (for its folder when copying)
    pub station: u64,
    pub station_name: String,
    pub path: PathBuf,
    pub jingle: bool,
    pub job: Job,
}

pub struct Outcome {
    pub task: Task,
    /// the track read in, or what was wrong; None when the work was stopped first
    pub result: Option<Result<Track, String>>,
}

pub struct Worker {
    tasks: Sender<Task>,
    outcomes: Receiver<Outcome>,
    /// the tasks sent since the worker was last idle, and how many of them are done
    pub sent: usize,
    pub done: usize,
    /// set to skip the tasks still waiting
    stopping: Arc<AtomicBool>,
}

impl Worker {
    /// Starts the thread, for the library in `folder`.
    pub fn start(folder: PathBuf) -> Worker {
        let (tasks, task_queue) = channel::<Task>();
        let (outcome_queue, outcomes) = channel();
        let stopping = Arc::new(AtomicBool::new(false));
        let stopping_seen = stopping.clone();
        std::thread::Builder::new()
            .name("reader".to_string())
            .spawn(move || {
                for task in task_queue {
                    let result = if stopping_seen.load(Ordering::SeqCst) {
                        None
                    } else {
                        Some(match &task.job {
                            Job::Add { copy } => stations::read_in(&folder, &task.station_name, &task.path, task.jingle, *copy),
                            Job::Recheck { file } => probe::track(&task.path, file.clone()),
                        })
                    };
                    if outcome_queue.send(Outcome { task, result }).is_err() {
                        break;
                    }
                }
            })
            .expect("a thread to read music files on");
        Worker { tasks, outcomes, sent: 0, done: 0, stopping }
    }

    pub fn send(&mut self, task: Task) {
        if self.tasks.send(task).is_ok() {
            self.sent += 1;
        }
    }

    pub fn busy(&self) -> bool {
        self.done < self.sent
    }

    /// Skips the tasks still waiting (their outcomes come back empty).
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
    }

    /// The outcomes that have come in. When all the tasks sent are done, the counts start
    /// again.
    pub fn receive(&mut self) -> Vec<Outcome> {
        let outcomes: Vec<Outcome> = self.outcomes.try_iter().collect();
        self.done += outcomes.len();
        if !self.busy() {
            (self.sent, self.done) = (0, 0);
            self.stopping.store(false, Ordering::SeqCst);
        }
        outcomes
    }
}
