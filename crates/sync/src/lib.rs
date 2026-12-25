//! Lets a phone and a computer keep the same data, straight from one to the
//! other. The computer listens, the phone calls. Until the first phone is
//! invited there is no listening and no key, and after the last one is gone
//! there is no listening either.
//!
//! What is sent and how it is brought together is in `caliper_core::sync`.

mod find;
mod keys;
mod talk;
mod wire;

use caliper_core::store::Store;
use caliper_protocol::ApiError;
use keys::{Keys, Peer, PORT};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use talk::{Flow, Problem};
use wire::{Channel, Message};

/// How long a code can be used.
const INVITED: Duration = Duration::from_secs(5 * 60);
/// How long the computer asks its user, and the phone waits for that.
const ASKED: Duration = Duration::from_secs(2 * 60);
const CONNECT: Duration = Duration::from_millis(2500);
const FIND: Duration = Duration::from_millis(1500);
/// Between two calls of an open phone that does not get through.
const PAUSES: [u64; 4] = [3, 10, 30, 60];
/// Strangers can take up no more than these.
const CALLERS: usize = 8;
const STACK: usize = 1024 * 1024;

/// The app around it.
pub trait Host: Send + Sync + 'static {
    fn with(&self, f: &mut dyn FnMut(&mut Store));
    /// Where others can reach this device, the likeliest first.
    fn addresses(&self) -> Vec<Ipv4Addr>;
    fn heard(&self, news: News);
}

pub enum News {
    /// What [`Link::state`] tells is different.
    Link,
    /// Data came in. `steps`: of AIs, for [`Store::sync_step`].
    Changed { steps: Vec<i64> },
}

pub struct Options {
    pub name: String,
    /// It calls. Otherwise it is called.
    pub phone: bool,
    /// Only within this device, for tests: then no firewall asks the user.
    pub local: bool,
}

pub struct Link {
    host: Arc<dyn Host>,
    options: Options,
    path: PathBuf,
    inner: Mutex<Inner>,
    turn: Condvar,
    /// One conversation at a time, on a phone.
    calling: Mutex<()>,
    callers: AtomicUsize,
}

struct Inner {
    keys: Keys,
    live: HashMap<String, Arc<Flow>>,
    /// Why it did not work with a device the last time.
    problems: HashMap<String, Problem>,
    // The computer
    serving: Option<Serving>,
    invite: Option<Invite>,
    asking: Option<Asking>,
    // The phone
    open: bool,
    /// The thread that calls while the app is open.
    runs: bool,
    /// Something is different: call now.
    hurry: bool,
    join: Option<(String, Vec<SocketAddr>)>,
    joining: Option<&'static str>,
    join_problem: Option<Problem>,
}

struct Serving {
    tcp: SocketAddr,
    udp: Option<SocketAddr>,
    stop: Arc<AtomicBool>,
}

#[derive(Clone)]
struct Invite {
    code: String,
    until: Instant,
    until_ms: i64,
}

struct Asking {
    name: String,
    answer: Option<bool>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).stack_size(STACK).spawn(f);
}

/// Names come from the other device and are shown here.
fn tidy(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    name.trim().to_string()
}

fn read_address(text: &str) -> Option<SocketAddr> {
    let text = text.trim();
    text.parse().ok().or_else(|| text.parse().ok().map(|ip: Ipv4Addr| (ip, PORT).into()))
}

impl Link {
    pub fn new(dir: &Path, host: Arc<dyn Host>, options: Options) -> Result<Arc<Self>, ApiError> {
        let (keys, path) = Keys::read(dir)?;
        let link = Arc::new(Link {
            host,
            options,
            path,
            inner: Mutex::new(Inner {
                keys,
                live: HashMap::new(),
                problems: HashMap::new(),
                serving: None,
                invite: None,
                asking: None,
                open: false,
                runs: false,
                hurry: false,
                join: None,
                joining: None,
                join_problem: None,
            }),
            turn: Condvar::new(),
            calling: Mutex::new(()),
            callers: AtomicUsize::new(0),
        });
        if !link.options.phone && !lock(&link.inner).keys.peers.is_empty() {
            // The port may be taken for now. The window says that nobody is there.
            let _ = link.serve();
        }
        Ok(link)
    }

    fn with<T>(&self, f: impl FnOnce(&mut Store) -> T) -> T {
        let (mut f, mut out) = (Some(f), None);
        self.host.with(&mut |store| out = f.take().map(|f| f(store)));
        out.expect("the host has a store")
    }

    pub fn state(&self) -> Value {
        let inner = lock(&self.inner);
        let peers: Vec<Value> = inner
            .keys
            .peers
            .iter()
            .map(|p| {
                json!({
                    "id": p.key, "name": p.name, "last_ms": p.last_ms, "live": inner.live.contains_key(&p.key),
                    "problem": inner.problems.get(&p.key),
                })
            })
            .collect();
        let invite = inner.invite.as_ref().map(|i| {
            let (a, rest) = i.code.split_at(4);
            let (b, c) = rest.split_at(4);
            let addresses = self.addresses(inner.keys.port);
            let uri = format!("caliper://pair?c={}&a={}", i.code, addresses.join(","));
            json!({ "code": format!("{a}-{b}-{c}"), "uri": uri, "addresses": addresses, "until_ms": i.until_ms })
        });
        json!({
            "role": if self.options.phone { "phone" } else { "computer" }, "name": self.options.name,
            "away": inner.keys.away, "peers": peers, "invite": invite,
            "asking": inner.asking.as_ref().map(|a| &a.name),
            "joining": inner.joining, "problem": inner.join_problem,
        })
    }

    /// Whether there is anything to do while the app is closed.
    pub fn wants_away(&self) -> bool {
        let inner = lock(&self.inner);
        inner.keys.away && !inner.keys.peers.is_empty()
    }

    /// The requests about it. None: this is not one of them.
    pub fn handle(self: &Arc<Self>, method: &str, params: &Value) -> Option<Result<Value, ApiError>> {
        let text = |name: &str| params[name].as_str().unwrap_or_default();
        let done = match (method, self.options.phone) {
            ("link_state", _) => Ok(()),
            ("link_forget", _) => self.forget(text("id")),
            ("link_invite", false) => self.invite(),
            ("link_cancel", false) => {
                self.end_invite(None);
                Ok(())
            }
            ("link_answer", false) => {
                if let Some(asking) = &mut lock(&self.inner).asking {
                    asking.answer = params["yes"].as_bool();
                }
                self.turn.notify_all();
                Ok(())
            }
            ("link_join", true) => {
                let at: Vec<&str> = params["addresses"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                self.join(text("code"), &at)
            }
            ("link_away", true) => {
                let mut inner = lock(&self.inner);
                inner.keys.away = params["on"].as_bool().unwrap_or(true);
                inner.keys.write(&self.path)
            }
            _ => return None,
        };
        Some(done.map(|()| self.state()))
    }

    /// Something was changed here: tell those that are connected.
    pub fn changed(&self) {
        for flow in lock(&self.inner).live.values() {
            flow.update(|s| s.news = true);
        }
    }

    /// The app ends: what was just changed is still told, if that is quick.
    pub fn part(&self) {
        self.changed();
        for _ in 0..20 {
            if lock(&self.inner).live.values().all(|flow| flow.update(|s| s.is_level())) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn forget(&self, id: &str) -> Result<(), ApiError> {
        let flow = {
            let mut inner = lock(&self.inner);
            inner.keys.peers.retain(|p| p.key != id);
            inner.problems.remove(id);
            inner.keys.write(&self.path)?;
            inner.live.remove(id)
        };
        // One that is not there learns of it when it calls.
        if let Some(flow) = flow {
            flow.update(|s| (s.queue, s.leave) = (vec![Message::Stranger], true));
        }
        self.rest();
        Ok(())
    }

    fn note(&self, peer: &str, problem: Option<Problem>) {
        let mut inner = lock(&self.inner);
        match problem {
            // It says that it does not know this device any more.
            Some(Problem::Stranger) => {
                inner.keys.peers.retain(|p| p.key != peer);
                inner.problems.remove(peer);
                if self.options.phone {
                    inner.join_problem = Some(Problem::Stranger);
                }
                let _ = inner.keys.write(&self.path);
            }
            Some(problem) => drop(inner.problems.insert(peer.into(), problem)),
            None => drop(inner.problems.remove(peer)),
        }
    }

    fn remember(&self, key: &str, name: &str, addresses: Vec<String>) -> Result<(), ApiError> {
        let mut inner = lock(&self.inner);
        if self.options.phone {
            inner.keys.peers.retain(|p| p.key == key);
        }
        match inner.keys.peers.iter_mut().find(|p| p.key == key) {
            Some(peer) => peer.name = tidy(name),
            None => inner.keys.peers.push(Peer { key: key.into(), name: tidy(name), addresses, last_ms: None }),
        }
        inner.keys.write(&self.path)
    }

    // The computer

    fn addresses(&self, port: u16) -> Vec<String> {
        let ips = if self.options.local { vec![Ipv4Addr::LOCALHOST] } else { self.host.addresses() };
        ips.into_iter().take(5).map(|ip| format!("{ip}:{port}")).collect()
    }

    fn invite(self: &Arc<Self>) -> Result<(), ApiError> {
        self.serve()?;
        let invite = Invite { code: keys::new_code()?, until: Instant::now() + INVITED, until_ms: now_ms() + INVITED.as_millis() as i64 };
        lock(&self.inner).invite = Some(invite.clone());
        let link = self.clone();
        spawn("link-invite", move || {
            let mut inner = lock(&link.inner);
            while inner.invite.as_ref().is_some_and(|i| i.code == invite.code) {
                let left = invite.until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    drop(inner);
                    return link.end_invite(Some(&invite.code));
                }
                inner = link.turn.wait_timeout(inner, left).unwrap_or_else(PoisonError::into_inner).0;
            }
        });
        Ok(())
    }

    /// None: whichever there is.
    fn end_invite(&self, code: Option<&str>) {
        {
            let mut inner = lock(&self.inner);
            if code.is_none() || inner.invite.as_ref().map(|i| i.code.as_str()) == code {
                inner.invite = None;
            }
        }
        self.turn.notify_all();
        self.rest();
        self.host.heard(News::Link);
    }

    fn serve(self: &Arc<Self>) -> Result<(), ApiError> {
        let mut inner = lock(&self.inner);
        if inner.serving.is_some() {
            return Ok(());
        }
        let failed = |e: io::Error| ApiError::new("listen", format!("Other devices cannot connect: {e}"));
        let ip = if self.options.local { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        let listener = TcpListener::bind((ip, inner.keys.port)).or_else(|_| TcpListener::bind((ip, 0))).map_err(failed)?;
        let tcp = listener.local_addr().map_err(failed)?;
        inner.keys.port = tcp.port();
        let stop = Arc::new(AtomicBool::new(false));
        let udp = UdpSocket::bind((ip, tcp.port())).ok();
        inner.serving = Some(Serving { tcp, udp: udp.as_ref().and_then(|s| s.local_addr().ok()), stop: stop.clone() });
        let public = inner.keys.public.clone();
        drop(inner);

        if let Some(socket) = udp {
            let (link, stop) = (self.clone(), stop.clone());
            spawn("link-find", move || {
                find::listen(socket, &public, tcp.port(), || lock(&link.inner).invite.is_some(), || stop.load(Ordering::SeqCst));
            });
        }
        let link = self.clone();
        spawn("link", move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(stream) = stream else {
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                };
                if link.callers.fetch_add(1, Ordering::SeqCst) >= CALLERS {
                    link.callers.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                let link = link.clone();
                spawn("link-caller", move || {
                    let channel = link.greet(stream);
                    link.callers.fetch_sub(1, Ordering::SeqCst);
                    if let Ok(Some((channel, new))) = channel {
                        link.answer(channel, new);
                    }
                });
            }
        });
        Ok(())
    }

    /// Stops listening when there is nobody to listen for.
    fn rest(&self) {
        let mut inner = lock(&self.inner);
        if !inner.keys.peers.is_empty() || inner.invite.is_some() || inner.asking.is_some() {
            return;
        }
        let Some(serving) = inner.serving.take() else { return };
        drop(inner);
        serving.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, serving.tcp.port()).into(), CONNECT);
        if let Some(udp) = serving.udp {
            find::wake(udp);
        }
    }

    /// Finds out who is there. The flag: one that has used the code.
    fn greet(&self, mut stream: TcpStream) -> io::Result<Option<(Channel, bool)>> {
        let mode = wire::answer(&mut stream)?;
        let (keys, invite) = {
            let inner = lock(&self.inner);
            (inner.keys.clone(), inner.invite.clone())
        };
        if mode == wire::MODE_KNOWN {
            let mut channel = wire::answer_known(stream, &keys)?;
            if keys.peer(&channel.peer).is_none() {
                channel.tx.send(&Message::Stranger)?;
                // Leaving before it has read that would take the words back.
                while channel.rx.receive(CONNECT).is_ok() {}
                return Ok(None);
            }
            return Ok(Some((channel, false)));
        }
        let Some(invite) = invite.filter(|i| i.until > Instant::now()) else { return Ok(None) };
        let channel = wire::answer_new(stream, &keys, &invite.code)?;
        // A code is good for one device.
        let mut inner = lock(&self.inner);
        if inner.invite.as_ref().is_none_or(|i| i.code != invite.code) || inner.asking.is_some() {
            return Ok(None);
        }
        inner.invite = None;
        inner.asking = Some(Asking { name: String::new(), answer: None });
        drop(inner);
        self.turn.notify_all();
        Ok(Some((channel, true)))
    }

    fn answer(&self, mut channel: Channel, new: bool) {
        if new {
            let yes = self.ask_user(&mut channel);
            lock(&self.inner).asking = None;
            self.host.heard(News::Link);
            if !yes.unwrap_or(false) {
                self.rest();
                return;
            }
        }
        self.converse(channel, false);
    }

    fn ask_user(&self, channel: &mut Channel) -> io::Result<bool> {
        let Message::Me { name, .. } = channel.rx.receive(CONNECT)? else { return Ok(false) };
        let end = Instant::now() + ASKED;
        {
            let mut inner = lock(&self.inner);
            inner.asking = Some(Asking { name: tidy(&name), answer: None });
        }
        self.host.heard(News::Link);
        let yes = loop {
            let answer = lock(&self.inner).asking.as_ref().and_then(|a| a.answer);
            if let Some(answer) = answer {
                break answer;
            }
            if Instant::now() > end {
                break false;
            }
            if channel.rx.is_gone(Duration::from_millis(300)) {
                return Ok(false);
            }
        };
        if yes && self.remember(&channel.peer, &name, vec![]).is_err() {
            channel.tx.send(&Message::Welcome(false))?;
            return Ok(false);
        }
        channel.tx.send(&Message::Welcome(yes))?;
        Ok(yes)
    }

    // The phone

    fn join(self: &Arc<Self>, code: &str, addresses: &[&str]) -> Result<(), ApiError> {
        let code = keys::read_code(code).ok_or_else(|| ApiError::new("code", "This is not a code for connecting."))?;
        let mut at = Vec::new();
        for address in addresses {
            at.push(read_address(address).ok_or_else(|| ApiError::new("address", format!("'{address}' is not an address.")))?);
        }
        {
            let mut inner = lock(&self.inner);
            inner.join = Some((code, at));
            inner.joining = Some("looking");
            inner.join_problem = None;
        }
        self.open();
        Ok(())
    }

    /// The app is in front: stay connected.
    pub fn open(self: &Arc<Self>) {
        let mut inner = lock(&self.inner);
        (inner.open, inner.hurry) = (true, true);
        for flow in inner.live.values() {
            flow.update(|s| s.end = false);
        }
        self.turn.notify_all();
        if inner.runs || !self.options.phone || inner.keys.peers.is_empty() && inner.join.is_none() {
            return;
        }
        inner.runs = true;
        drop(inner);
        let link = self.clone();
        spawn("link", move || link.stay());
    }

    /// The app is left. What is on its way still gets there.
    pub fn close(&self) {
        let mut inner = lock(&self.inner);
        inner.open = false;
        for flow in inner.live.values() {
            flow.update(|s| s.end = true);
        }
        self.turn.notify_all();
    }

    fn stay(self: Arc<Self>) {
        let mut failed = 0;
        loop {
            let (join, peer) = {
                let mut inner = lock(&self.inner);
                if !inner.open || inner.join.is_none() && inner.keys.peers.is_empty() {
                    inner.runs = false;
                    return;
                }
                inner.hurry = false;
                (inner.join.take(), inner.keys.peers.first().cloned())
            };
            let calling = lock(&self.calling);
            let through = match join {
                Some((code, addresses)) => self.call_new(&code, addresses),
                None => peer.is_some_and(|peer| self.call(&peer, false)),
            };
            drop(calling);
            failed = if through { 0 } else { failed + 1 };
            let pause = Duration::from_secs(PAUSES[(failed as usize).clamp(1, PAUSES.len()) - 1]);
            let inner = lock(&self.inner);
            let _ = self.turn.wait_timeout_while(inner, pause, |i| i.open && !i.hurry && i.join.is_none());
        }
    }

    /// Calls once and leaves when both have the same. Returns whether it worked.
    pub fn once(&self) -> bool {
        let peer = {
            let inner = lock(&self.inner);
            if inner.open {
                return true;
            }
            inner.keys.peers.first().cloned()
        };
        let Some(peer) = peer else { return true };
        let _calling = lock(&self.calling);
        self.call(&peer, true)
    }

    fn call(&self, peer: &Peer, once: bool) -> bool {
        let keys = lock(&self.inner).keys.clone();
        let known: Vec<SocketAddr> = peer.addresses.iter().filter_map(|a| a.parse().ok()).collect();
        let port = known.first().map_or(PORT, SocketAddr::port);
        let call = |at: Vec<SocketAddr>| {
            self.connect(at).into_iter().find_map(|stream| wire::call_known(stream, &keys, &peer.key).ok())
        };
        let channel = call(known).or_else(|| call(find::ask(Some(&peer.key), port, self.options.local, FIND).unwrap_or_default()));
        match channel {
            Some(channel) => self.converse(channel, once),
            None => {
                self.note(&peer.key, Some(Problem::Away));
                self.host.heard(News::Link);
                false
            }
        }
    }

    /// Tries all at once, and returns those that answer, the quickest first.
    fn connect(&self, at: Vec<SocketAddr>) -> mpsc::Receiver<TcpStream> {
        let (tx, rx) = mpsc::channel();
        for address in at {
            let tx = tx.clone();
            spawn("link-connect", move || {
                if let Ok(stream) = TcpStream::connect_timeout(&address, CONNECT) {
                    let _ = tx.send(stream);
                }
            });
        }
        rx
    }

    fn call_new(&self, code: &str, mut at: Vec<SocketAddr>) -> bool {
        let outcome = self.introduce(code, &mut at);
        {
            let mut inner = lock(&self.inner);
            inner.joining = None;
            inner.join_problem = outcome.as_ref().err().copied();
        }
        self.host.heard(News::Link);
        outcome.is_ok_and(|channel| self.converse(channel, false))
    }

    fn introduce(&self, code: &str, at: &mut Vec<SocketAddr>) -> Result<Channel, Problem> {
        let keys = lock(&self.inner).keys.clone();
        let mut answered = false;
        let mut call = |at: Vec<SocketAddr>| {
            self.connect(at).into_iter().find_map(|stream| {
                answered = true;
                let at = stream.peer_addr().ok()?;
                Some((wire::call_new(stream, &keys, code).ok()?, at))
            })
        };
        let found = call(std::mem::take(at)).or_else(|| call(find::ask(None, PORT, self.options.local, FIND).unwrap_or_default()));
        let Some((mut channel, at)) = found else {
            return Err(if answered { Problem::Code } else { Problem::Away });
        };
        let me = Message::Me { name: self.options.name.clone(), device: String::new(), addresses: vec![] };
        channel.tx.send(&me).map_err(|_| Problem::Code)?;
        lock(&self.inner).joining = Some("waiting");
        self.host.heard(News::Link);
        match channel.rx.receive(ASKED + CONNECT) {
            Ok(Message::Welcome(true)) => {}
            _ => return Err(Problem::Refused),
        }
        self.remember(&channel.peer, "", vec![at.to_string()]).map_err(|_| Problem::Write)?;
        Ok(channel)
    }
}

#[cfg(test)]
mod tests;
