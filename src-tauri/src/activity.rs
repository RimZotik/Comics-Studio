use super::*;
use std::sync::Mutex;

// Independent of comic.json so viewing a page cannot invalidate a running step.
static LOCK: Mutex<()> = Mutex::new(());
const FILE: &str = "activity.json";

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Activity {
    sent: u64,
    waiting: bool,
    unseen: Vec<String>,
}
fn load(b: &Book) -> R<Activity> {
    if !b.dir.join(FILE).try_exists().map_err(err)? {
        return Ok(Activity::default());
    }
    serde_json::from_slice(&b.read(FILE)?).map_err(err)
}
fn save(b: &Book, a: &Activity) -> R<()> {
    b.put(FILE, &serde_json::to_vec(a).map_err(err)?)
}
pub fn card(b: &Book, mut value: Value) -> Value {
    let _guard = LOCK.lock().unwrap();
    let a = load(b).unwrap_or_default();
    value["sent"] = json!(a.sent);
    value["waiting"] = json!(a.waiting);
    value["unread"] = json!(!a.unseen.is_empty());
    value
}
pub fn start(b: &Book, d: &Value) -> R<()> {
    let _guard = LOCK.lock().unwrap();
    let mut a = load(b)?;
    a.sent = d["sent"].as_u64().unwrap_or_else(now);
    a.waiting = true;
    save(b, &a)
}
pub fn complete(b: &Book, previous: &Value) -> R<()> {
    let _guard = LOCK.lock().unwrap();
    let mut a = load(b)?;
    let pages = b.data["pages"].as_array().unwrap();
    a.unseen.retain(|name| pages.iter().any(|v| v == name));
    for (i, p) in pages.iter().enumerate() {
        if previous[i] != *p {
            if let Some(name) = p.as_str() {
                if !a.unseen.iter().any(|v| v == name) {
                    a.unseen.push(name.into());
                }
            }
        }
    }
    a.waiting = matches!(b.data["stage"].as_str(), Some("idea" | "plan" | "cover"))
        || b.data["plan"]
            .as_array()
            .is_some_and(|plan| plan.len() > pages.len());
    save(b, &a)
}
pub fn seen(b: &Book, name: &str) -> R<Value> {
    let _guard = LOCK.lock().unwrap();
    let mut a = load(b)?;
    let before = a.unseen.len();
    a.unseen.retain(|s| s != name);
    if a.unseen.len() != before {
        save(b, &a)?;
    }
    Ok(json!(!a.unseen.is_empty()))
}
pub fn toggle(b: &mut Book) -> R<Value> {
    let _guard = LOCK.lock().unwrap();
    b.toggle()
}
#[test]
fn user_order_and_unseen_revisions() {
    init().unwrap();
    let mut a = Book::create(true).unwrap();
    let b = Book::create(true).unwrap();
    start(&a, &json!({"sent":1})).unwrap();
    start(&b, &json!({"sent":2})).unwrap();
    a.data["stage"] = json!("pages");
    a.data["plan"] = json!(["a", "b"]);
    a.data["pages"] = json!(["x"]);
    complete(&a, &json!([])).unwrap();
    let rows = list().unwrap();
    assert_eq!(rows[0]["id"], b.data["id"]);
    assert_eq!(rows[1]["waiting"], true);
    assert_eq!(rows[1]["unread"], true);
    assert_eq!(rows[1]["title"], "Скрытый");
    assert!(!fs::read(a.dir.join(FILE)).unwrap().starts_with(b"{"));
    a.data["pages"] = json!(["x", "y"]);
    complete(&a, &json!(["x"])).unwrap();
    assert_eq!(seen(&a, "x").unwrap(), true);
    assert_eq!(seen(&a, "y").unwrap(), false);
    assert_eq!(list().unwrap()[1]["waiting"], false);
    a.data["pages"] = json!(["z", "y"]);
    complete(&a, &json!(["x", "y"])).unwrap();
    assert_eq!(list().unwrap()[1]["unread"], true);
    fs::remove_dir_all(root()).unwrap();
}
