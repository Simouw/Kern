use std::sync::Arc;

use rcode_schema::{Event, EventPayload};
use rcode_storage::{Result, Store};
use tokio::sync::broadcast;

/// Typed live event bus. Every event is persisted **before** it is broadcast, so
/// reconnecting clients can replay the durable log without gaps.
#[derive(Clone)]
pub struct EventBus {
    store: Arc<Store>,
    tx: broadcast::Sender<Event>,
}

impl EventBus {
    pub fn new(store: Arc<Store>) -> Self {
        let (tx, _) = broadcast::channel(1024);
        Self { store, tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }

    pub fn publish(&self, aggregate: &str, payload: EventPayload) -> Result<Event> {
        let event = self.store.append_event(aggregate, payload)?;
        // A send error only means nobody is listening; persistence already happened.
        let _ = self.tx.send(event.clone());
        Ok(event)
    }

    pub fn replay(&self, aggregate: &str, after: u64, limit: u32) -> Result<Vec<Event>> {
        self.store.list_events(aggregate, after, limit)
    }

    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }
}
