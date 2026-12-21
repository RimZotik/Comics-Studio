use super::R;
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, LazyLock, Mutex,
};

static ACTIVE: LazyLock<Mutex<HashMap<String, (String, Signal)>>> = LazyLock::new(Default::default);
#[derive(Default, Clone)]
pub struct Signal(Arc<AtomicBool>);
impl Signal {
    pub fn check(&self) -> R<()> {
        if self.0.load(Ordering::Acquire) {
            Err("Запрос остановлен. Можно уточнить и продолжить.".into())
        } else {
            Ok(())
        }
    }
}
pub struct Job {
    id: String,
    pub signal: Signal,
}
impl Job {
    pub fn start(id: &str, token: &str) -> R<Self> {
        let mut active = ACTIVE.lock().unwrap();
        if active.contains_key(id) {
            return Err("В этом комиксе уже идёт работа".into());
        }
        let job = Self {
            id: id.into(),
            signal: Signal::default(),
        };
        active.insert(job.id.clone(), (token.into(), job.signal.clone()));
        Ok(job)
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        ACTIVE.lock().unwrap().remove(&self.id);
    }
}
pub fn busy() -> bool {
    !ACTIVE.lock().unwrap().is_empty()
}
pub fn cancel(id: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let active = ACTIVE.lock().unwrap();
    if let Some((current, signal)) = active.get(id) {
        if current == token {
            signal.0.store(true, Ordering::Release);
            return true;
        }
    }
    false
}

#[test]
fn isolated_jobs_and_stale_stop() {
    let a = Job::start("test-a", "one").unwrap();
    let b = Job::start("test-b", "two").unwrap();
    assert!(Job::start("test-a", "three").is_err());
    assert!(!cancel("test-a", "two"));
    assert!(cancel("test-a", "one"));
    assert!(a.signal.check().is_err());
    assert!(b.signal.check().is_ok());
    drop(a);
    let next = Job::start("test-a", "new").unwrap();
    assert!(!cancel("test-a", "one"));
    assert!(next.signal.check().is_ok());
}
