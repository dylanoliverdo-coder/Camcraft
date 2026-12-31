//! Provenance: world-owned LRU for the #6555 content-keyed computations.

use std::collections::{BTreeMap, VecDeque};
use std::mem::size_of;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use flecs_ecs::core::{WorldProvider, WorldRef};
use flecs_ecs::prelude::World;

use super::Kind;
use crate::cl::Move;
use crate::stock_sim::Dexel;

const BYTE_BUDGET: usize = 256 * 1024 * 1024;
type Slot = (Kind, u64);
pub(super) type State = Result<Arc<Dexel>, Arc<str>>;
type Cancel = crate::machining2d::GenError;

pub(super) struct ChainStore {
    cache: Mutex<Cache>,
    /// The paths that a plan holds now, under the key of the prefix that each one ends (#9581): plans of one time share them.
    paths: Mutex<BTreeMap<u64, Weak<[Move]>>>,
    budget: usize,
    op_sweeps: AtomicUsize,
    chain_misses: AtomicUsize,
}

#[derive(Default)]
struct Cache {
    entries: BTreeMap<Slot, Entry>,
    tails: BTreeMap<Slot, Slot>,
    bytes: usize,
    tick: u64,
}

struct Entry {
    state: State,
    bytes: usize,
    touched: u64,
    group: Slot,
}

pub(super) struct Pending {
    entries: VecDeque<(Slot, State, usize)>,
    bytes: usize,
    budget: usize,
}

impl Pending {
    pub(super) fn push(&mut self, kind: Kind, key: u64, state: State) {
        let payload = match &state {
            Ok(dex) => dex.prior_cache_bytes(),
            Err(error) => error.len(),
        };
        // Charge payload, Arc header, and the slot and tail table records.
        // The extra record allowances cover bucket slack and control bytes.
        let bytes = payload.saturating_add(2 * size_of::<usize>() + 2 * size_of::<(Slot, Entry)>() + 4 * size_of::<Slot>());
        if bytes > self.budget {
            return;
        }
        while bytes > self.budget - self.bytes {
            if let Some((_, _, size)) = self.entries.pop_front() {
                self.bytes -= size;
            }
        }
        self.bytes += bytes;
        self.entries.push_back(((kind, key), state, bytes));
    }
}

impl ChainStore {
    pub(super) fn new(budget: usize) -> Self {
        Self { cache: Mutex::default(), paths: Mutex::default(), budget, op_sweeps: AtomicUsize::new(0), chain_misses: AtomicUsize::new(0) }
    }

    pub(super) fn pending(&self) -> Pending {
        Pending { entries: VecDeque::new(), budget: self.budget, bytes: 0 }
    }

    pub(super) fn deepest(&self, kind: Kind, root: u64, keys: &[u64], batch: bool) -> Option<(usize, State)> {
        let mut cache = self.cache.lock().ok()?;
        let tick = cache.next_tick();
        let last = keys.len().checked_sub(1)?;
        for (i, &key) in keys.iter().enumerate().rev() {
            let slot = (kind, key);
            if let Some(entry) = cache.entries.get_mut(&slot) {
                // Checking a malformed batch can choose a different error
                // from an earlier prefix. Reuse its exact tail diagnosis.
                if i != last && (batch || entry.state.is_err()) {
                    continue;
                }
                entry.touched = tick;
                let state = entry.state.clone();
                if i == last {
                    cache.tails.insert((kind, root), slot);
                }
                return Some((i + 1, state));
            }
        }
        None
    }

    pub(super) fn publish(&self, kind: Kind, root: u64, tail: u64, pending: Pending) -> Result<(), Cancel> {
        let mut evicted = Vec::new();
        if let Ok(mut cache) = self.cache.lock() {
            camcraft_motion::cancel::check_inner()?;
            let group = (kind, root);
            let tail = (kind, tail);
            if pending.entries.back().is_some_and(|(slot, _, _)| *slot == tail) {
                cache.tails.insert(group, tail);
            }
            for (slot, state, bytes) in pending.entries {
                if cache.entries.contains_key(&slot) {
                    evicted.push(state);
                    continue;
                }
                while bytes > self.budget - cache.bytes {
                    let Some(victim) = cache.oldest() else { break };
                    if let Some(entry) = cache.remove(victim) {
                        evicted.push(entry.state);
                    }
                }
                let touched = cache.next_tick();
                cache.bytes += bytes;
                cache.entries.insert(slot, Entry { state, bytes, touched, group });
            }
            // Eviction can remove a group while its new tail is pending.
            if cache.entries.contains_key(&tail) {
                cache.tails.insert(group, tail);
            }
        }
        // A grid or history allocation can have many tiles. Release it
        // after leaving the lock the caller thread uses for staging.
        drop(evicted);
        Ok(())
    }

    /// The path under `key` that another plan holds, or the one of `copy`.
    pub(super) fn path(&self, key: u64, copy: impl FnOnce() -> Option<Vec<Move>>) -> Option<Arc<[Move]>> {
        let held = self.paths.lock().ok().and_then(|paths| paths.get(&key).and_then(Weak::upgrade));
        if held.is_some() {
            return held;
        }
        let path: Arc<[Move]> = copy()?.into();
        if let Ok(mut paths) = self.paths.lock() {
            paths.retain(|_, path| path.strong_count() > 0);
            paths.insert(key, Arc::downgrade(&path));
        }
        Some(path)
    }

    pub(super) fn sweep(&self) {
        self.op_sweeps.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn miss(&self) {
        self.chain_misses.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn op_sweeps(&self) -> usize {
        self.op_sweeps.load(Ordering::Relaxed)
    }

    pub(super) fn chain_misses(&self) -> usize {
        self.chain_misses.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(super) fn stats(&self) -> (usize, usize) {
        (self.op_sweeps(), self.chain_misses())
    }

    #[cfg(test)]
    pub(super) fn usage(&self) -> (usize, usize) {
        let cache = self.cache.lock().unwrap();
        (cache.entries.len(), cache.bytes)
    }

    #[cfg(test)]
    pub(super) fn budget_for_test(&self) -> usize {
        self.budget
    }
}

impl Cache {
    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.saturating_add(1);
        self.tick
    }

    fn oldest(&self) -> Option<Slot> {
        // Keep the latest consumed tail of each lattice and grid kind
        // while it fits. The budget wins if live tails alone exceed it.
        self.entries.iter().min_by_key(|(slot, e)| (self.tails.get(&e.group) == Some(*slot), e.touched))
            .map(|(slot, _)| *slot)
    }

    fn remove(&mut self, slot: Slot) -> Option<Entry> {
        let entry = self.entries.remove(&slot)?;
        self.bytes -= entry.bytes;
        if self.tails.get(&entry.group) == Some(&slot) {
            self.tails.remove(&entry.group);
        }
        Some(entry)
    }
}

// Each Flecs world registers a destruction callback when its store is
// first used. An empty slot keeps that registration across document
// resets. A late job can finish with its own store, detached from the world.
static WORLDS: Mutex<BTreeMap<usize, Option<Arc<ChainStore>>>> = Mutex::new(BTreeMap::new());

fn release(world: WorldRef<'_>) {
    let store = WORLDS.lock().ok().and_then(|mut worlds| worlds.remove(&(world.world_ptr() as usize)));
    drop(store);
}

pub(crate) fn reset(world: &World) {
    let world = world.real_world();
    let store = WORLDS.lock().ok()
        .and_then(|mut worlds| worlds.get_mut(&(world.world_ptr() as usize)).and_then(Option::take));
    drop(store);
}

pub(super) fn of(world: &World) -> Arc<ChainStore> {
    let world = world.real_world();
    let Ok(mut worlds) = WORLDS.lock() else {
        return Arc::new(ChainStore::new(BYTE_BUDGET));
    };
    let slot = worlds.entry(world.world_ptr() as usize).or_insert_with(|| {
        world.on_destroyed(release);
        None
    });
    Arc::clone(slot.get_or_insert_with(|| Arc::new(ChainStore::new(BYTE_BUDGET))))
}

#[cfg(test)]
pub(super) fn with_budget_for_test(world: &World, budget: usize) -> Arc<ChainStore> {
    let _ = of(world);
    let store = Arc::new(ChainStore::new(budget));
    let world = world.real_world();
    let mut worlds = WORLDS.lock().unwrap();
    worlds.insert(world.world_ptr() as usize, Some(Arc::clone(&store)));
    store
}
