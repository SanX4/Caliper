//! A connection to the app that starts it when needed and survives a restart.

use crate::launch;
use caliper_protocol::pipe::Client;
use caliper_protocol::{Actor, ApiError};
use serde_json::Value;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Session {
    pub actor: Actor,
    client: Option<Client>,
    calls: u64,
}

impl Session {
    pub fn new(actor: Actor) -> Self {
        Session { actor, client: None, calls: 0 }
    }

    /// Every call carries a key, so sending it again after a broken connection
    /// cannot do the work twice.
    pub fn call(
        &mut self,
        method: &str,
        params: Value,
        key: Option<String>,
    ) -> io::Result<Result<Value, ApiError>> {
        self.calls += 1;
        let key = key.unwrap_or_else(|| {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
            format!("{}-{}-{}", std::process::id(), now.as_nanos(), self.calls)
        });
        if let Some(client) = &mut self.client {
            if let Ok(result) = client.call(method, params.clone(), Some(&key)) {
                return Ok(result);
            }
            self.client = None;
        }
        let mut client = launch::connect_or_start(&self.actor)?;
        let result = client.call(method, params, Some(&key))?;
        self.client = Some(client);
        Ok(result)
    }
}
