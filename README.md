# flux-ephemeral

An in-memory task lifecycle ledger: tasks are spawned with a TTL and CPU
and memory budgets, started, completed, cancelled, expired by a
caller-supplied clock, and failed when a reported budget is exceeded.
The `sandboxed` flag is a label the caller sets; this crate contains no
sandbox.

```toml
[dependencies]
flux-ephemeral = "0.1.1"
```

## Why it exists

What state is each short-lived task in, and which ones have outlived
their TTL or budget? `Manager` answers that as a pure state machine over
a `Vec<Task>`: no threads, no clock, no processes. Earlier documentation
called this "sandboxed task lifecycle" — the sandbox does not exist here;
`sandboxed: bool` is stored and never enforced, and any isolation is the
host's job. For actually running work use a process/container runtime;
for deciding how many workers to run use
[flux-autoscale](https://github.com/SuperInstance/flux-autoscale).

## Theory

States: `Spawned → Running → Completed | Cancelled | Expired | Failed`,
plus `Spawned → Cancelled | Expired`. Terminal states
(`Completed`, `Cancelled`, `Expired`, `Failed`) have no outgoing
transitions; every mutator returns `Err(&str)` on a wrong-state or
unknown id and changes nothing. Time is caller-supplied `u64` in
whatever unit the caller chooses (the crate never reads a clock):
`spawn_at(..., now)` sets `deadline = now + ttl` (saturating);
`spawn(...)` is `spawn_at` with `now = 0`, so its deadline is `ttl`
itself — ticking it with epoch time expires it immediately. `tick(now)`
expires every `Spawned` or `Running` task with `now >= deadline`
(expiry at the deadline, not after it) and returns their ids in spawn
order. Budgets: `report_cpu` *accumulates* (saturating) and fails the
task when the total strictly exceeds `cpu_budget` — spending exactly the
budget is allowed; `report_mem` *sets* current usage (it does not
accumulate) and fails the task when the reported value strictly exceeds
`mem_budget`. That asymmetry is easy to miss, so it is pinned by tests.
Ids increase from 1 and are never reused; tasks are never removed, so
the ledger grows without bound and every lookup is a linear scan,
O(tasks).

## Worked example

A task spawned at t=0 with TTL 10 is alive at t=9 and expired at t=10.
A CPU budget of 100 accepts reports of 60 then 40 (total exactly 100).

```rust
use flux_ephemeral::{Manager, TaskState};

let mut m = Manager::new();
let id = m.spawn_at("job", 1, 10, 100, 1024, false, 0);
m.start(id).unwrap();
assert!(m.report_cpu(id, 60).is_ok());
assert!(m.report_cpu(id, 40).is_ok()); // exactly at budget
assert_eq!(m.tick(9), Vec::<u32>::new());
assert_eq!(m.tick(10), vec![id]); // expires at the deadline
assert_eq!(m.find(id).unwrap().state, TaskState::Expired);
assert!(m.complete(id, 0, b"late").is_err()); // terminal
```

## API guide

`Manager::new()`; `spawn(name, owner, ttl, cpu_budget, mem_budget,
sandboxed) -> u32` and `spawn_at(..., now)`; `start`, `complete(id,
result_code, output)`, `cancel`, `report_cpu`, `report_mem` all return
`Result<(), &str>`; `tick(now) -> Vec<u32>`; `find(id) -> Option<&Task>`,
`by_owner(owner)`, `by_state(state)` read. Failure mode is always the
`Err(&str)` above; no panics on unknown ids. Costs are O(tasks) per
operation.

## Honest limitations

- No sandbox, no execution, no clock, no threads: a ledger, not a
  runtime. `sandboxed` enforces nothing.
- Tasks are never removed and there is no removal API; memory grows
  with total tasks ever spawned.
- `spawn` without `now` anchors deadlines at 0 (see Theory) — prefer
  `spawn_at`.
- Budgets are honour-system reports; nothing measures real CPU or
  memory.
- Error type is `&str`, not a named error enum.

## Not this? Look next

- Need to decide how many workers/streams to run? Use
  [flux-autoscale](https://github.com/SuperInstance/flux-autoscale).
- Need liveness/health state rather than task state? Use
  [flux-keeper](https://github.com/SuperInstance/flux-keeper).
- Need real isolation? Use containers or a microVM; this crate will
  happily label a task `sandboxed` while it runs anywhere.

## Goes with

Recipe: autoscaler decides stream count → host spawns tasks here with
TTL/budgets → host runs them elsewhere and reports CPU/memory → `tick`
on the host's clock reaps expired ids. Companions:
[flux-autoscale](https://github.com/SuperInstance/flux-autoscale)
(count) and [flux-keeper](https://github.com/SuperInstance/flux-keeper)
(liveness). Handoff types: `u32` task ids, `u64` caller time,
`Result<(), &str>` per transition.

## Help improve / expand

- Add `remove_terminal()` returning reaped tasks; invariant: ids of
  surviving tasks unchanged, `find` on a reaped id returns `None`.
- Replace `&str` errors with a named `Error` enum (breaking; major
  bump) distinguishing unknown id from wrong state.
- A sequence of calls that moves a task out of a terminal state
  falsifies the state machine — submit it.

## References

- Saltzer, J. H. & Schroeder, M. D. (1975). The protection of
  information in computer systems. *Proc. IEEE* 63(9). (Why a boolean
  flag is not a sandbox: complete mediation.)

MIT. Zero dependencies.
