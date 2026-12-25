//! What two devices say once they are connected. Both do the same: tell what is
//! new here, take in what is new there. The line stays open while the phone app
//! is; a change on one side then shows on the other at once.

use crate::wire::{Channel, Message, Sender};
use crate::{lock, now_ms, Link, News};
use caliper_core::sync::Hello;
use caliper_protocol::ApiError;
use serde::Serialize;
use std::io;
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

/// How often the phone says that it is still there when nothing happens.
const PING: Duration = Duration::from_secs(50);
const SILENCE: Duration = Duration::from_secs(130);
const FIRST: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// Nobody answers.
    Away,
    /// The code is wrong or too old.
    Code,
    /// The user of the computer did not agree.
    Refused,
    /// The other device does not know this one, or no longer.
    Stranger,
    /// This app is older than the other one.
    UpdateHere,
    UpdateThere,
    /// The copy that is made before the first exchange, or the list of devices.
    Write,
    Lost,
}

impl From<io::Error> for Problem {
    fn from(_: io::Error) -> Self {
        Problem::Lost
    }
}

/// A conversation that is going on.
pub struct Flow {
    state: Mutex<State>,
    turn: Condvar,
    stream: TcpStream,
}

#[derive(Default)]
pub struct State {
    /// There may be something new to tell.
    pub news: bool,
    /// To be said first.
    pub queue: Vec<Message>,
    /// Leave once both have the same.
    pub end: bool,
    /// Leave after what is in the queue.
    pub leave: bool,
    closed: bool,
    sent: i64,
    /// Up to where the other side has it.
    have: i64,
    /// Everything there was on the other side has arrived.
    whole: bool,
    /// The timer as the other side knows it.
    running: Vec<i64>,
    /// That both had the same was written down once.
    kept: bool,
}

impl State {
    pub fn is_level(&self) -> bool {
        self.whole && !self.news && self.have >= self.sent
    }
}

impl Flow {
    pub fn update<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        let out = f(&mut lock(&self.state));
        self.turn.notify_all();
        out
    }

    fn close(&self) {
        self.update(|s| s.closed = true);
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

impl Link {
    /// Keeps both the same until one of them leaves. Returns whether they were
    /// able to talk.
    pub(crate) fn converse(&self, channel: Channel, once: bool) -> bool {
        let peer = channel.peer.clone();
        let outcome = self.exchange(channel, once);
        let problem = outcome.as_ref().err().copied().filter(|p| *p != Problem::Lost);
        self.note(&peer, problem);
        self.rest();
        self.host.heard(News::Link);
        outcome.is_ok()
    }

    fn exchange(&self, channel: Channel, once: bool) -> Result<(), Problem> {
        let Channel { mut tx, mut rx, peer } = channel;
        let phone = self.options.phone;
        self.with(|s| s.sync_on(!phone)).map_err(|_| Problem::Write)?;
        let mine = |peer: Option<&str>| self.with(|s| s.sync_hello(peer)).map_err(|_| Problem::Write);
        let device = mine(None)?.device;
        let port = lock(&self.inner).keys.port;
        let addresses = if phone { vec![] } else { self.addresses(port) };
        tx.send(&Message::Me { name: self.options.name.clone(), device, addresses })?;
        let (name, device, addresses) = match rx.receive(FIRST)? {
            Message::Me { name, device, addresses } => (name, device, addresses),
            Message::Stranger => return Err(Problem::Stranger),
            _ => return Err(Problem::Lost),
        };
        let own = mine(Some(&device))?;
        tx.send(&Message::Hello(own.clone()))?;
        let Message::Hello(theirs) = rx.receive(FIRST)? else { return Err(Problem::Lost) };
        if theirs.schema != own.schema {
            return Err(if theirs.schema > own.schema { Problem::UpdateHere } else { Problem::UpdateThere });
        }
        if theirs.device != device {
            return Err(Problem::Lost);
        }
        let since = self.with(|s| s.sync_begin(&device, &theirs.have)).map_err(|_| Problem::Lost)?;

        let state = State { news: true, end: once, ..Default::default() };
        let flow = Arc::new(Flow { state: Mutex::new(state), turn: Condvar::new(), stream: tx.stream()? });
        self.begin(&peer, &name, addresses, &flow)?;
        let outcome = std::thread::scope(|threads| {
            let sender = std::thread::Builder::new()
                .name("link-send".into())
                .stack_size(crate::STACK)
                .spawn_scoped(threads, || {
                    let _ = self.tell(&flow, &mut tx, &device, &peer, since);
                    flow.close();
                });
            let outcome = self.listen(&flow, &mut rx, &theirs, &peer);
            flow.close();
            drop(sender);
            outcome
        });
        self.finish(&peer, &flow);
        outcome
    }

    fn begin(&self, peer: &str, name: &str, addresses: Vec<String>, flow: &Arc<Flow>) -> Result<(), Problem> {
        let old = {
            let mut inner = lock(&self.inner);
            // The user may have taken it off the list in the meantime.
            let known = inner.keys.peers.iter_mut().find(|p| p.key == peer).ok_or(Problem::Lost)?;
            known.name = crate::tidy(name);
            if !addresses.is_empty() {
                known.addresses = addresses;
            }
            let _ = inner.keys.write(&self.path);
            // The app was closed while this one still called.
            if self.options.phone && !inner.open {
                flow.update(|s| s.end = true);
            }
            inner.problems.remove(peer);
            inner.live.insert(peer.into(), flow.clone())
        };
        // It has come back before it was noticed that it had gone.
        if let Some(old) = old {
            old.close();
        }
        self.host.heard(News::Link);
        Ok(())
    }

    fn finish(&self, peer: &str, flow: &Arc<Flow>) {
        let mut inner = lock(&self.inner);
        if inner.live.get(peer).is_some_and(|f| Arc::ptr_eq(f, flow)) {
            inner.live.remove(peer);
        }
        if !inner.keys.peers.is_empty() {
            let _ = inner.keys.write(&self.path);
        }
    }

    fn tell(&self, flow: &Flow, tx: &mut Sender, device: &str, peer: &str, mut since: i64) -> Result<(), Problem> {
        let mut first = true;
        loop {
            let (queue, news) = {
                let mut s = lock(&flow.state);
                loop {
                    if s.closed || s.end && s.is_level() && s.queue.is_empty() {
                        return Ok(());
                    }
                    if s.news || !s.queue.is_empty() {
                        break;
                    }
                    if s.leave {
                        return Ok(());
                    }
                    if !self.options.phone {
                        s = flow.turn.wait(s).unwrap_or_else(PoisonError::into_inner);
                        continue;
                    }
                    let (next, waited) = flow.turn.wait_timeout(s, PING).unwrap_or_else(PoisonError::into_inner);
                    s = next;
                    if waited.timed_out() {
                        s.queue.push(Message::Ping);
                    }
                }
                (std::mem::take(&mut s.queue), std::mem::take(&mut s.news))
            };
            for message in &queue {
                tx.send(message)?;
            }
            // In parts, when there is much of it.
            let mut more = news;
            while more {
                let (batch, upto) = self.with(|s| s.sync_collect(device, since)).map_err(|_| Problem::Lost)?;
                since = upto;
                more = batch.more;
                let tells = flow.update(|s| {
                    let tells = first || !batch.is_empty() || !more && s.running != batch.running();
                    if tells {
                        s.sent = batch.upto();
                        s.running = batch.running();
                    }
                    tells
                });
                if tells {
                    tx.send(&Message::Batch(batch))?;
                }
                first &= more;
            }
            self.check(flow, peer);
        }
    }

    /// Notes the time if both have the same now.
    fn check(&self, flow: &Flow, peer: &str) {
        let Some(kept) = flow.update(|s| s.is_level().then(|| std::mem::replace(&mut s.kept, true))) else { return };
        let mut inner = lock(&self.inner);
        if let Some(known) = inner.keys.peers.iter_mut().find(|p| p.key == peer) {
            known.last_ms = Some(now_ms());
            if !kept {
                let _ = inner.keys.write(&self.path);
            }
        }
    }

    fn listen(&self, flow: &Flow, rx: &mut crate::wire::Receiver, from: &Hello, peer: &str) -> Result<(), Problem> {
        let mut steps = Vec::new();
        let mut changed = false;
        let outcome = loop {
            let message = match rx.receive(SILENCE) {
                Ok(message) => message,
                // It left, or this side did.
                Err(_) => break Ok(()),
            };
            match message {
                Message::Batch(batch) => {
                    let applied = match self.with(|s| s.sync_apply(from, &batch)) {
                        Ok(applied) => applied,
                        Err(ApiError { .. }) => break Err(Problem::Lost),
                    };
                    changed |= applied.changed;
                    steps.extend(applied.sets);
                    if !batch.more && std::mem::take(&mut changed) {
                        self.host.heard(News::Changed { steps: std::mem::take(&mut steps) });
                    }
                    flow.update(|s| {
                        s.queue.push(Message::Have(batch.upto()));
                        if !batch.more {
                            s.whole = true;
                            s.running = batch.running();
                            // What followed from it here, and for other devices.
                            s.news = true;
                        }
                    });
                    if !batch.more && lock(&self.inner).live.len() > 1 {
                        self.changed();
                    }
                }
                Message::Have(upto) => flow.update(|s| s.have = s.have.max(upto)),
                Message::Ping if !self.options.phone => flow.update(|s| s.queue.push(Message::Ping)),
                Message::Stranger => break Err(Problem::Stranger),
                _ => {}
            }
            self.check(flow, peer);
        };
        if changed {
            self.host.heard(News::Changed { steps });
        }
        outcome
    }
}
