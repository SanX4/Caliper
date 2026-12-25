use super::*;
use caliper_core::store::{system_clock, Store};
use caliper_protocol::Actor;

struct App {
    store: Mutex<Store>,
    news: AtomicUsize,
    steps: Mutex<Vec<i64>>,
}

impl Host for App {
    fn with(&self, f: &mut dyn FnMut(&mut Store)) {
        f(&mut lock(&self.store))
    }
    fn addresses(&self) -> Vec<Ipv4Addr> {
        vec![Ipv4Addr::LOCALHOST]
    }
    fn heard(&self, news: News) {
        self.news.fetch_add(1, Ordering::SeqCst);
        if let News::Changed { steps } = news {
            lock(&self.steps).extend(steps);
        }
    }
}

struct Device {
    app: Arc<App>,
    link: Arc<Link>,
    dir: PathBuf,
}

fn device(test: &str, name: &str, phone: bool) -> Device {
    let dir = std::env::temp_dir().join(format!("caliper-link-{test}-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    start(dir, name, phone)
}

fn start(dir: PathBuf, name: &str, phone: bool) -> Device {
    let store = Store::open(&dir.join("test.db"), system_clock()).unwrap();
    let app = Arc::new(App { store: Mutex::new(store), news: AtomicUsize::new(0), steps: Mutex::default() });
    let link = Link::new(&dir, app.clone(), Options { name: name.into(), phone, local: true }).unwrap();
    // Tests run at the same time, and beside the real app.
    if lock(&link.inner).keys.peers.is_empty() {
        lock(&link.inner).keys.port = 0;
    }
    Device { app, link, dir }
}

impl Device {
    fn ask(&self, method: &str, params: Value) -> Value {
        self.link.handle(method, &params).unwrap().unwrap()
    }
    fn state(&self) -> Value {
        self.link.state()
    }
    fn by(&self, actor: Actor, method: &str, params: Value) -> Value {
        let reply = lock(&self.app.store).call(method, params, &actor, None).unwrap();
        self.link.changed();
        reply.value
    }
    fn add(&self, text: &str) {
        self.by(Actor::user(), "add_tasks", json!({ "tasks": [{ "text": text }] }));
    }
    fn titles(&self) -> Vec<String> {
        let found = lock(&self.app.store).call("get_view", json!({ "view": "inbox" }), &Actor::user(), None).unwrap();
        let mut out: Vec<String> =
            found.value["tasks"].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().to_string()).collect();
        out.sort();
        out
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "waited in vain: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn pair(pc: &Device, phone: &Device) {
    let invite = pc.ask("link_invite", json!({}))["invite"].clone();
    phone.ask("link_join", json!({ "code": invite["code"], "addresses": invite["addresses"] }));
    until("the question", || pc.state()["asking"] == "Phone");
    assert_eq!(phone.state()["joining"], "waiting");
    let told = |title: &str| phone.titles().contains(&title.to_string());
    assert!(!told("Not for the phone") && (told("And back") || !told("From the PC")), "nothing before the user agrees");
    pc.ask("link_answer", json!({ "yes": true }));
    until("a connection", || pc.state()["peers"][0]["live"] == true && phone.state()["peers"][0]["live"] == true);
}

#[test]
fn a_phone_and_a_computer_share_a_list() {
    let (pc, phone) = (device("share", "PC", false), device("share", "Phone", true));
    pc.add("From the PC");
    phone.add("From the phone");
    pair(&pc, &phone);
    let both = ["From the PC", "From the phone"];
    until("one list", || pc.titles() == both && phone.titles() == both);
    until("a time", || pc.state()["peers"][0]["last_ms"].is_i64() && phone.state()["peers"][0]["last_ms"].is_i64());
    assert_eq!((&pc.state()["peers"][0]["name"], &phone.state()["peers"][0]["name"]), (&json!("Phone"), &json!("PC")));
    // Both have a copy of what was there before.
    for d in [&pc, &phone] {
        let kept = std::fs::read_dir(d.dir.join("backups")).unwrap().flatten().map(|f| f.file_name().into_string().unwrap());
        assert_eq!(kept.filter(|n| n.contains("before-connect")).count(), 1);
    }

    // At once, in both directions, an AI's step with its name.
    let began = Instant::now();
    pc.by(Actor::ai("claude"), "add_tasks", json!({ "tasks": [{ "text": "By an AI" }] }));
    until("the AI's task", || phone.titles().len() == 3);
    println!("there after {:?}", began.elapsed());
    until("the news of it", || lock(&phone.app.steps).len() == 1);
    let (name, change) = lock(&phone.app.store).sync_step(lock(&phone.app.steps)[0]).unwrap();
    assert_eq!((name.as_str(), &change.items["count"]), ("claude", &json!(1)));
    phone.add("And back");
    until("the phone's task", || pc.titles().len() == 4);
    phone.by(Actor::user(), "undo", json!({ "change_id": change.id }));
    until("the undo", || pc.titles().len() == 3);

    // Then it is quiet.
    std::thread::sleep(Duration::from_millis(300));
    let before = (pc.app.news.load(Ordering::SeqCst), phone.app.news.load(Ordering::SeqCst));
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(before, (pc.app.news.load(Ordering::SeqCst), phone.app.news.load(Ordering::SeqCst)));

    // Away, and called now and then.
    phone.link.close();
    until("the end", || pc.state()["peers"][0]["live"] == false && phone.state()["peers"][0]["live"] == false);
    pc.add("While away");
    phone.add("On the way");
    std::thread::sleep(Duration::from_millis(100));
    assert!(!phone.titles().contains(&"While away".to_string()));
    assert!(phone.link.wants_away() && phone.link.once());
    assert_eq!(phone.titles(), pc.titles());
    assert_eq!(phone.titles().len(), 5);
    until("the end again", || pc.state()["peers"][0]["live"] == false);

    // Open again, and disconnected on the computer.
    phone.link.open();
    until("a connection", || pc.state()["peers"][0]["live"] == true);
    let id = pc.state()["peers"][0]["id"].clone();
    pc.ask("link_forget", json!({ "id": id }));
    until("the phone to know", || phone.state()["peers"] == json!([]));
    assert_eq!(phone.state()["problem"], "stranger");
    assert!(lock(&pc.link.inner).serving.is_none(), "nobody to listen for");
    pc.add("Not for the phone");

    // Connected again, it goes on where it was.
    pair(&pc, &phone);
    until("one list again", || pc.titles() == phone.titles());
    assert_eq!(phone.titles().len(), 6);
    let id = phone.state()["peers"][0]["id"].clone();
    phone.ask("link_forget", json!({ "id": id }));
    until("the computer to know", || pc.state()["peers"] == json!([]));
}

#[test]
fn only_with_the_code_and_a_yes() {
    let (pc, phone) = (device("code", "PC", false), device("code", "Phone", true));
    assert!(lock(&pc.link.inner).serving.is_none(), "it does not listen before it is asked to");
    let invite = pc.ask("link_invite", json!({}))["invite"].clone();
    let join = |code: &Value| {
        phone.ask("link_join", json!({ "code": code, "addresses": invite["addresses"] }));
    };
    join(&json!("AAAA-BBBB-CCCC"));
    until("the wrong code", || phone.state()["problem"] == "code");
    assert_eq!(pc.state()["asking"], Value::Null);
    join(&invite["code"]);
    until("the question", || pc.state()["asking"] == "Phone");
    assert_eq!(pc.state()["invite"], Value::Null, "used up");
    pc.ask("link_answer", json!({ "yes": false }));
    until("the no", || phone.state()["problem"] == "refused");
    until("the end of it", || pc.state()["asking"] == Value::Null);
    assert_eq!((&pc.state()["peers"], &phone.state()["peers"]), (&json!([]), &json!([])));
    until("no listening", || lock(&pc.link.inner).serving.is_none());
    join(&invite["code"]);
    until("nobody", || phone.state()["problem"] == "away");
    assert!(phone.link.handle("link_join", &json!({ "code": "x" })).unwrap().is_err());
    assert!(phone.link.handle("link_invite", &json!({})).is_none());

    // One that the computer does not know, though it knows the computer.
    pair(&pc, &phone);
    lock(&pc.link.inner).keys.peers[0].key = "00".repeat(32);
    let flow = lock(&pc.link.inner).live.values().next().cloned().unwrap();
    phone.link.close();
    drop(flow);
    until("the end", || phone.state()["peers"][0]["live"] == false);
    phone.link.once();
    assert_eq!(phone.state()["problem"], "stranger");
}

#[test]
fn it_finds_a_computer_that_has_started_again() {
    let (pc, phone) = (device("again", "PC", false), device("again", "Phone", true));
    pair(&pc, &phone);
    until("a time", || pc.state()["peers"][0]["last_ms"].is_i64());
    phone.link.close();
    until("the end", || pc.state()["peers"][0]["live"] == false);
    let port = lock(&pc.link.inner).keys.port;
    // As if it were off.
    {
        let mut inner = lock(&pc.link.inner);
        let peers = std::mem::take(&mut inner.keys.peers);
        drop(inner);
        pc.link.rest();
        lock(&pc.link.inner).keys.peers = peers;
    }
    phone.add("Meanwhile");
    assert!(!phone.link.once());
    assert_eq!(phone.state()["peers"][0]["problem"], "away");
    let dir = pc.dir.clone();
    drop(pc);
    let pc = start(dir, "PC", false);
    assert_eq!(lock(&pc.link.inner).keys.port, port);
    // It is not where it was: then it is asked for.
    lock(&phone.link.inner).keys.peers[0].addresses = vec![format!("127.0.0.2:{port}")];
    assert!(phone.link.once());
    assert_eq!(pc.titles(), ["Meanwhile"]);
    assert_eq!(phone.state()["peers"][0]["problem"], Value::Null);
}
