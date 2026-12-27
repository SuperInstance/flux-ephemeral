#![doc = include_str!("../README.md")]
#[derive(Clone, Debug, PartialEq)]
pub enum TaskState {
    Spawned,
    Running,
    Completed,
    Cancelled,
    Expired,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Task {
    pub id: u32,
    pub name: String,
    pub state: TaskState,
    pub owner_id: u16,
    pub created: u64,
    pub deadline: u64,
    pub ttl: u64,
    pub cpu_budget: u64,
    pub cpu_used: u64,
    pub mem_budget: u32,
    pub mem_used: u32,
    pub sandboxed: bool,
    pub result_code: i32,
    pub output: Vec<u8>,
}

pub struct Manager {
    tasks: Vec<Task>,
    next_id: u32,
}

impl Default for Manager {
    fn default() -> Self {
        Self::new()
    }
}

impl Manager {
    pub fn new() -> Self {
        Self {
            tasks: Vec::new(),
            next_id: 1,
        }
    }

    pub fn spawn(
        &mut self,
        name: &str,
        owner: u16,
        ttl: u64,
        cpu_budget: u64,
        mem_budget: u32,
        sandboxed: bool,
    ) -> u32 {
        let now = 0u64; // caller should set created/deadline externally if needed
        let id = self.next_id;
        self.next_id += 1;
        self.tasks.push(Task {
            id,
            name: name.to_string(),
            state: TaskState::Spawned,
            owner_id: owner,
            created: now,
            deadline: now.saturating_add(ttl),
            ttl,
            cpu_budget,
            cpu_used: 0,
            mem_budget,
            mem_used: 0,
            sandboxed,
            result_code: 0,
            output: Vec::new(),
        });
        id
    }

    // Eight parameters mirror the task record fields; a builder would be a breaking API change.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_at(
        &mut self,
        name: &str,
        owner: u16,
        ttl: u64,
        cpu_budget: u64,
        mem_budget: u32,
        sandboxed: bool,
        now: u64,
    ) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.tasks.push(Task {
            id,
            name: name.to_string(),
            state: TaskState::Spawned,
            owner_id: owner,
            created: now,
            deadline: now.saturating_add(ttl),
            ttl,
            cpu_budget,
            cpu_used: 0,
            mem_budget,
            mem_used: 0,
            sandboxed,
            result_code: 0,
            output: Vec::new(),
        });
        id
    }

    pub fn find(&self, id: u32) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    fn find_mut(&mut self, id: u32) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }

    pub fn start(&mut self, id: u32) -> Result<(), &str> {
        let task = self.find_mut(id).ok_or("task not found")?;
        match task.state {
            TaskState::Spawned => {
                task.state = TaskState::Running;
                Ok(())
            }
            _ => Err("task not in Spawned state"),
        }
    }

    pub fn complete(&mut self, id: u32, result: i32, output: &[u8]) -> Result<(), &str> {
        let task = self.find_mut(id).ok_or("task not found")?;
        match task.state {
            TaskState::Running => {
                task.state = TaskState::Completed;
                task.result_code = result;
                task.output = output.to_vec();
                Ok(())
            }
            _ => Err("task not in Running state"),
        }
    }

    pub fn cancel(&mut self, id: u32) -> Result<(), &str> {
        let task = self.find_mut(id).ok_or("task not found")?;
        match task.state {
            TaskState::Spawned | TaskState::Running => {
                task.state = TaskState::Cancelled;
                Ok(())
            }
            _ => Err("task not cancellable"),
        }
    }

    pub fn tick(&mut self, now: u64) -> Vec<u32> {
        let mut expired = Vec::new();
        for task in &mut self.tasks {
            if (task.state == TaskState::Spawned || task.state == TaskState::Running)
                && now >= task.deadline
            {
                task.state = TaskState::Expired;
                expired.push(task.id);
            }
        }
        expired
    }

    pub fn report_cpu(&mut self, id: u32, cycles: u64) -> Result<(), &str> {
        let task = self.find_mut(id).ok_or("task not found")?;
        match task.state {
            TaskState::Running => {
                task.cpu_used = task.cpu_used.saturating_add(cycles);
                if task.cpu_used > task.cpu_budget {
                    task.state = TaskState::Failed;
                    return Err("cpu budget exceeded");
                }
                Ok(())
            }
            _ => Err("task not Running"),
        }
    }

    pub fn report_mem(&mut self, id: u32, bytes: u32) -> Result<(), &str> {
        let task = self.find_mut(id).ok_or("task not found")?;
        match task.state {
            TaskState::Running => {
                task.mem_used = bytes;
                if bytes > task.mem_budget {
                    task.state = TaskState::Failed;
                    return Err("mem budget exceeded");
                }
                Ok(())
            }
            _ => Err("task not Running"),
        }
    }

    pub fn by_owner(&self, owner: u16) -> Vec<&Task> {
        self.tasks.iter().filter(|t| t.owner_id == owner).collect()
    }

    pub fn by_state(&self, state: TaskState) -> Vec<&Task> {
        self.tasks.iter().filter(|t| t.state == state).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_manager_is_empty() {
        let m = Manager::new();
        assert!(m.tasks.is_empty());
    }

    #[test]
    fn spawn_returns_incrementing_id() {
        let mut m = Manager::new();
        let a = m.spawn("a", 1, 100, 10, 1024, false);
        let b = m.spawn("b", 1, 100, 10, 1024, false);
        assert_eq!(a, 1);
        assert_eq!(b, 2);
    }

    #[test]
    fn spawn_sets_defaults() {
        let mut m = Manager::new();
        let id = m.spawn("test", 5, 200, 50, 4096, true);
        let t = m.find(id).unwrap();
        assert_eq!(t.name, "test");
        assert_eq!(t.owner_id, 5);
        assert_eq!(t.ttl, 200);
        assert_eq!(t.cpu_budget, 50);
        assert_eq!(t.mem_budget, 4096);
        assert_eq!(t.state, TaskState::Spawned);
        assert!(t.sandboxed);
        assert_eq!(t.cpu_used, 0);
        assert_eq!(t.mem_used, 0);
        assert!(t.output.is_empty());
    }

    #[test]
    fn find_missing_returns_none() {
        let m = Manager::new();
        assert!(m.find(999).is_none());
    }

    #[test]
    fn start_spawned_task() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 10, 1024, false);
        assert!(m.start(id).is_ok());
        assert_eq!(m.find(id).unwrap().state, TaskState::Running);
    }

    #[test]
    fn start_nonexistent_fails() {
        let mut m = Manager::new();
        assert!(m.start(99).is_err());
    }

    #[test]
    fn start_already_running_fails() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 10, 1024, false);
        m.start(id).unwrap();
        assert!(m.start(id).is_err());
    }

    #[test]
    fn complete_running_task() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 10, 1024, false);
        m.start(id).unwrap();
        assert!(m.complete(id, 0, b"ok").is_ok());
        let t = m.find(id).unwrap();
        assert_eq!(t.state, TaskState::Completed);
        assert_eq!(t.result_code, 0);
        assert_eq!(t.output, b"ok");
    }

    #[test]
    fn complete_non_running_fails() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 10, 1024, false);
        assert!(m.complete(id, 0, b"").is_err());
    }

    #[test]
    fn cancel_spawned_task() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 10, 1024, false);
        assert!(m.cancel(id).is_ok());
        assert_eq!(m.find(id).unwrap().state, TaskState::Cancelled);
    }

    #[test]
    fn cancel_running_task() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 10, 1024, false);
        m.start(id).unwrap();
        assert!(m.cancel(id).is_ok());
        assert_eq!(m.find(id).unwrap().state, TaskState::Cancelled);
    }

    #[test]
    fn cancel_completed_task_fails() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 10, 1024, false);
        m.start(id).unwrap();
        m.complete(id, 0, b"").unwrap();
        assert!(m.cancel(id).is_err());
    }

    #[test]
    fn tick_expires_tasks() {
        let mut m = Manager::new();
        let id = m.spawn_at("x", 1, 10, 50, 1024, false, 0);
        m.start(id).unwrap();
        let expired = m.tick(20);
        assert_eq!(expired, vec![id]);
        assert_eq!(m.find(id).unwrap().state, TaskState::Expired);
    }

    #[test]
    fn tick_does_not_expire_before_deadline() {
        let mut m = Manager::new();
        let id = m.spawn_at("x", 1, 100, 50, 1024, false, 0);
        m.start(id).unwrap();
        let expired = m.tick(50);
        assert!(expired.is_empty());
        assert_eq!(m.find(id).unwrap().state, TaskState::Running);
    }

    #[test]
    fn tick_skips_completed() {
        let mut m = Manager::new();
        let id = m.spawn_at("x", 1, 5, 50, 1024, false, 0);
        m.start(id).unwrap();
        m.complete(id, 0, b"").unwrap();
        let expired = m.tick(100);
        assert!(expired.is_empty());
        assert_eq!(m.find(id).unwrap().state, TaskState::Completed);
    }

    #[test]
    fn report_cpu_accumulates() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 100, 1024, false);
        m.start(id).unwrap();
        assert!(m.report_cpu(id, 30).is_ok());
        assert_eq!(m.find(id).unwrap().cpu_used, 30);
        assert!(m.report_cpu(id, 40).is_ok());
        assert_eq!(m.find(id).unwrap().cpu_used, 70);
    }

    #[test]
    fn report_cpu_over_budget_fails() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 10, 1024, false);
        m.start(id).unwrap();
        assert!(m.report_cpu(id, 20).is_err());
        assert_eq!(m.find(id).unwrap().state, TaskState::Failed);
    }

    #[test]
    fn report_mem_over_budget_fails() {
        let mut m = Manager::new();
        let id = m.spawn("x", 1, 100, 10, 1024, false);
        m.start(id).unwrap();
        assert!(m.report_mem(id, 2000).is_err());
        assert_eq!(m.find(id).unwrap().state, TaskState::Failed);
    }

    #[test]
    fn by_owner_filters() {
        let mut m = Manager::new();
        m.spawn("a", 1, 100, 10, 1024, false);
        m.spawn("b", 2, 100, 10, 1024, false);
        m.spawn("c", 1, 100, 10, 1024, false);
        assert_eq!(m.by_owner(1).len(), 2);
        assert_eq!(m.by_owner(2).len(), 1);
        assert_eq!(m.by_owner(99).len(), 0);
    }

    #[test]
    fn by_state_filters() {
        let mut m = Manager::new();
        let id = m.spawn_at("x", 1, 100, 50, 1024, false, 0);
        m.start(id).unwrap();
        m.complete(id, 0, b"").unwrap();
        assert_eq!(m.by_state(TaskState::Spawned).len(), 0);
        assert_eq!(m.by_state(TaskState::Completed).len(), 1);
    }
}
