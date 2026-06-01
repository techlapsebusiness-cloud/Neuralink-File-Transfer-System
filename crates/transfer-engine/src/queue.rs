use neuralink_shared::{TransferProgress, TransferStatus};
use parking_lot::RwLock;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
struct PriorityItem {
    priority: u8,
    transfer_id: u64,
}

impl PartialEq for PriorityItem {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority && self.transfer_id == other.transfer_id
    }
}

impl Eq for PriorityItem {}

impl PartialOrd for PriorityItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PriorityItem {
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority.cmp(&other.priority).then_with(|| other.transfer_id.cmp(&self.transfer_id))
    }
}

/// Per-transfer control handles for cancel/pause.
#[derive(Debug, Clone)]
pub struct TransferControl {
    pub cancel: CancellationToken,
    pub paused: Arc<AtomicBool>,
}

impl TransferControl {
    pub fn new() -> Self {
        Self { cancel: CancellationToken::new(), paused: Arc::new(AtomicBool::new(false)) }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub fn check_pause(&self) {
        while self.paused.load(AtomicOrdering::Relaxed) && !self.cancel.is_cancelled() {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

impl Default for TransferControl {
    fn default() -> Self {
        Self::new()
    }
}

/// Transfer queue with prioritization and lifecycle control.
pub struct TransferQueue {
    active: RwLock<Vec<TransferProgress>>,
    queued: RwLock<VecDeque<u64>>,
    heap: RwLock<BinaryHeap<PriorityItem>>,
    next_id: RwLock<u64>,
    controls: RwLock<HashMap<u64, TransferControl>>,
}

impl TransferQueue {
    pub fn new() -> Self {
        Self {
            active: RwLock::new(Vec::new()),
            queued: RwLock::new(VecDeque::new()),
            heap: RwLock::new(BinaryHeap::new()),
            next_id: RwLock::new(1),
            controls: RwLock::new(HashMap::new()),
        }
    }

    pub fn allocate_id(&self) -> u64 {
        let mut id = self.next_id.write();
        let current = *id;
        *id += 1;
        current
    }

    pub fn register_control(&self, transfer_id: u64) -> TransferControl {
        let control = TransferControl::new();
        self.controls.write().insert(transfer_id, control.clone());
        control
    }

    pub fn control(&self, transfer_id: u64) -> Option<TransferControl> {
        self.controls.read().get(&transfer_id).cloned()
    }

    pub fn remove_control(&self, transfer_id: u64) {
        self.controls.write().remove(&transfer_id);
    }

    pub fn enqueue(&self, transfer_id: u64, priority: u8) {
        self.queued.write().push_back(transfer_id);
        self.heap.write().push(PriorityItem { priority, transfer_id });
    }

    pub fn add_active(&self, progress: TransferProgress) {
        self.register_control(progress.transfer_id);
        self.active.write().push(progress);
    }

    pub fn update(&self, transfer_id: u64, bytes_done: u64, speed_bps: u64) {
        let mut active = self.active.write();
        if let Some(t) = active.iter_mut().find(|t| t.transfer_id == transfer_id) {
            t.bytes_done = bytes_done;
            t.speed_bps = speed_bps;
            if t.bytes_total > bytes_done && speed_bps > 0 {
                t.eta_secs = Some((t.bytes_total - bytes_done) / speed_bps);
            }
        }
    }

    pub fn set_status(&self, transfer_id: u64, status: TransferStatus) {
        let mut active = self.active.write();
        if let Some(t) = active.iter_mut().find(|t| t.transfer_id == transfer_id) {
            t.status = status;
        }
        if matches!(
            status,
            TransferStatus::Completed | TransferStatus::Cancelled | TransferStatus::Failed
        ) {
            self.remove_control(transfer_id);
        }
    }

    pub fn active_transfers(&self) -> Vec<TransferProgress> {
        self.active.read().clone()
    }

    pub fn cancel(&self, transfer_id: u64) -> bool {
        if let Some(ctrl) = self.control(transfer_id) {
            ctrl.cancel.cancel();
            self.set_status(transfer_id, TransferStatus::Cancelled);
            return true;
        }
        false
    }

    pub fn pause(&self, transfer_id: u64) -> bool {
        if let Some(ctrl) = self.control(transfer_id) {
            ctrl.paused.store(true, AtomicOrdering::Relaxed);
            self.set_status(transfer_id, TransferStatus::Paused);
            return true;
        }
        false
    }

    pub fn resume(&self, transfer_id: u64) -> bool {
        if let Some(ctrl) = self.control(transfer_id) {
            ctrl.paused.store(false, AtomicOrdering::Relaxed);
            self.set_status(transfer_id, TransferStatus::Active);
            return true;
        }
        false
    }
}

impl Default for TransferQueue {
    fn default() -> Self {
        Self::new()
    }
}
