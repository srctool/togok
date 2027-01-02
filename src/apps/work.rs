use super::*;
use std::sync::Mutex;
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Priority {
    order: Mutex<Vec<PathBuf>>,
}

impl Priority {
    pub fn update(&self, paths: Vec<PathBuf>) {
        *self.order.lock().unwrap() = paths;
    }

    // Read the latest viewport between jobs. Running traversals are not interrupted.
    fn take(&self, pending: &mut BTreeMap<PathBuf, AppEntry>) -> Option<AppEntry> {
        let mut order = self.order.lock().unwrap();
        while let Some(path) = order.pop() {
            if let Some(app) = pending.remove(&path) {
                return Some(app);
            }
        }
        pending.pop_first().map(|(_, app)| app)
    }

    pub fn measure(&self, list: Vec<AppEntry>, publish: impl Fn(AppEntry) + Sync) {
        let start = Instant::now();
        let count = list.len();
        let pending = Mutex::new(list.into_iter().map(|a| (a.path.clone(), a)).collect());
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(4).min(count);
        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| {
                    loop {
                        let next = self.take(&mut pending.lock().unwrap());
                        let Some(mut app) = next else { break };
                        app.measure();
                        publish(app);
                    }
                });
            }
        });
        timing("sizing", start, count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_changes_apply_to_pending_work() {
        let mut jobs = ["a", "b", "c", "d"]
            .into_iter()
            .map(|name| {
                (
                    PathBuf::from(name),
                    AppEntry {
                        name: name.into(),
                        ..Default::default()
                    },
                )
            })
            .collect();
        let priority = Priority::default();
        priority.update(vec!["a".into(), "b".into(), "d".into()]);
        assert_eq!(priority.take(&mut jobs).unwrap().name, "d");
        priority.update(vec!["b".into(), "c".into()]);
        assert_eq!(priority.take(&mut jobs).unwrap().name, "c");
        assert_eq!(priority.take(&mut jobs).unwrap().name, "b");
        assert_eq!(priority.take(&mut jobs).unwrap().name, "a");
    }
}
