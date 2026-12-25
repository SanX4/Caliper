//! What to tell the screens when data came in from another device.

use caliper_core::store::Store;
use serde_json::{json, Value};

/// More are only counted: the list of them all is one tap away.
const TOLD: usize = 20;

/// `steps`: those of AIs that were not known here, see `caliper_sync::News`.
pub fn event(store: &Store, steps: &[i64]) -> Value {
    let told: Vec<Value> = steps
        .iter()
        .take(TOLD)
        .filter_map(|id| store.sync_step(*id))
        .map(|(by, change)| json!({ "by": by, "by_kind": "ai", "change_id": change.id, "changes": change.items }))
        .collect();
    json!({ "by_kind": "device", "count": steps.len(), "steps": told })
}
