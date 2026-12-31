//! Hands the client of the crate to the test script: texts in, texts out.

use js_sys::Function;
use station::web::{Direct, Heard, Station, permission};
use station::wire::{Order, Pass, Trouble};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static OPEN: RefCell<Option<Station>> = const { RefCell::new(None) };
    static DIRECT: RefCell<Option<Direct>> = const { RefCell::new(None) };
}

fn told(t: Trouble) -> JsValue {
    serde_json::to_string(&t).unwrap_or_default().into()
}

fn station() -> Result<Station, JsValue> {
    OPEN.with_borrow(Clone::clone).ok_or_else(|| "not open".into())
}

#[wasm_bindgen]
pub async fn may() -> String {
    format!("{:?}", permission().await)
}

#[wasm_bindgen]
pub async fn pair(address: String, code: String) -> Result<String, JsValue> {
    Station::pair(&address, &code, "Chrome in a test").await.map(|p| serde_json::to_string(&p).unwrap_or_default()).map_err(told)
}

#[wasm_bindgen]
pub async fn open(pass: String, heard: Function) -> Result<String, JsValue> {
    let pass: Pass = serde_json::from_str(&pass).map_err(|e| e.to_string())?;
    let news = move |h: Heard| {
        let text = match h {
            Heard::News(n) => serde_json::to_string(&n).unwrap_or_default(),
            Heard::Gone => "\"gone\"".into(),
        };
        let _ = heard.call1(&JsValue::NULL, &text.into());
    };
    let (station, welcome) = Station::open(&pass, news).await.map_err(told)?;
    OPEN.set(Some(station));
    Ok(serde_json::to_string(&welcome).unwrap_or_default())
}

#[wasm_bindgen]
pub async fn print(order: String, file: web_sys::Blob) -> Result<String, JsValue> {
    let order: Order = serde_json::from_str(&order).map_err(|e| e.to_string())?;
    station()?.print(order, &file).await.map(|j| serde_json::to_string(&j).unwrap_or_default()).map_err(told)
}

#[wasm_bindgen]
pub async fn stop(printer: String) -> Result<(), JsValue> {
    station()?.stop(&printer).await.map_err(told)
}

#[wasm_bindgen]
pub fn close() {
    OPEN.set(None);
}

fn direct() -> Result<Direct, JsValue> {
    DIRECT.with_borrow(Clone::clone).ok_or_else(|| "nobody found".into())
}

#[wasm_bindgen]
pub async fn find(address: String, key: String) -> Result<String, JsValue> {
    let (direct, printer) = Direct::find(&address, &key).await.map_err(told)?;
    let sort = serde_json::to_value(&direct.0).unwrap_or_default();
    DIRECT.set(Some(direct));
    Ok(serde_json::json!({"door": sort, "printer": printer}).to_string())
}

#[wasm_bindgen]
pub async fn look() -> Result<String, JsValue> {
    direct()?.look().await.map(|p| serde_json::to_string(&p).unwrap_or_default()).map_err(told)
}

#[wasm_bindgen]
pub async fn print_directly(order: String, file: web_sys::Blob, heard: Function) -> Result<String, JsValue> {
    let order: Order = serde_json::from_str(&order).map_err(|e| e.to_string())?;
    let tell = move |share: f64| drop(heard.call1(&JsValue::NULL, &share.into()));
    direct()?.print(&order, &file, tell).await.map(|j| serde_json::to_string(&j).unwrap_or_default()).map_err(told)
}

#[wasm_bindgen]
pub async fn act(what: String) -> Result<(), JsValue> {
    let direct = direct()?;
    match what.as_str() {
        "pause" => direct.pause().await,
        "resume" => direct.resume().await,
        _ => direct.stop().await,
    }
    .map_err(told)
}
