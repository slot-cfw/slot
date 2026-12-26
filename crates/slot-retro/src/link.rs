use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

pub trait LinkChannel: Send {
    fn send(&mut self, flags: i32, buf: &[u8]);

    fn try_recv(&mut self) -> Option<Vec<u8>>;

    fn is_closed(&self) -> bool {
        false
    }

    fn send_end(&mut self) {}

    fn peer_ended(&self) -> bool {
        false
    }
}

#[derive(Default)]
pub struct LoopbackLink {
    queue: VecDeque<Vec<u8>>,
}

impl LinkChannel for LoopbackLink {
    fn send(&mut self, _flags: i32, buf: &[u8]) {
        self.queue.push_back(buf.to_vec());
    }

    fn try_recv(&mut self) -> Option<Vec<u8>> {
        self.queue.pop_front()
    }
}

#[derive(Clone, Default)]
pub struct Link(Arc<LinkState>);

#[derive(Default)]
struct LinkState {
    inbound: Mutex<VecDeque<Vec<u8>>>,
    outbound: Mutex<VecDeque<Vec<u8>>>,
    active: AtomicBool,
}

fn lock(queue: &Mutex<VecDeque<Vec<u8>>>) -> MutexGuard<'_, VecDeque<Vec<u8>>> {
    queue.lock().unwrap_or_else(|e| e.into_inner())
}

impl Link {
    pub fn push_inbound(&self, packet: Vec<u8>) {
        lock(&self.0.inbound).push_back(packet);
    }

    pub fn take_inbound(&self) -> Option<Vec<u8>> {
        lock(&self.0.inbound).pop_front()
    }

    pub fn push_outbound(&self, packet: Vec<u8>) {
        lock(&self.0.outbound).push_back(packet);
    }

    pub fn take_outbound(&self) -> Option<Vec<u8>> {
        lock(&self.0.outbound).pop_front()
    }

    pub fn is_active(&self) -> bool {
        self.0.active.load(Ordering::Acquire)
    }

    pub fn set_active(&self, active: bool) {
        self.0.active.store(active, Ordering::Release);
    }

    pub fn clear(&self) {
        lock(&self.0.inbound).clear();
        lock(&self.0.outbound).clear();
    }
}
