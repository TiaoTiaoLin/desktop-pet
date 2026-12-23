//! Commands by name with JSON arguments, as the web pages call them.
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

use serde::Serialize;
use serde::de::DeserializeOwned;
pub use serde_json::Value;

use crate::{AppHandle, State};

pub struct Call {
    pub(crate) app: AppHandle,
    pub(crate) args: Value,
    pub(crate) channel: Option<Arc<dyn Fn(Value) + Send + Sync>>,
}

pub type Reply = Result<Value, Value>;

pub enum Answer {
    Now(Reply),
    Later(Pin<Box<dyn Future<Output = Reply> + Send>>),
}

pub type Command = fn(Call) -> Result<Answer, String>;

pub(crate) static COMMANDS: OnceLock<fn(&str) -> Option<Command>> = OnceLock::new();

pub fn reply<T: Serialize, E: Serialize>(r: Result<T, E>) -> Reply {
    match r {
        Ok(v) => serde_json::to_value(v).map_err(|e| Value::String(e.to_string())),
        Err(e) => Err(serde_json::to_value(e).unwrap_or(Value::Null)),
    }
}

/// Something a command can ask for: the app, its state, a channel, or an argument.
pub trait CommandArg: Sized {
    fn from_call(call: &Call, name: &str) -> Result<Self, String>;
}

impl CommandArg for AppHandle {
    fn from_call(call: &Call, _: &str) -> Result<Self, String> {
        Ok(call.app.clone())
    }
}

impl<T: Send + Sync + 'static> CommandArg for State<'static, T> {
    fn from_call(call: &Call, _: &str) -> Result<Self, String> {
        Ok(call.app.state_of())
    }
}

impl CommandArg for crate::WebviewWindow {
    fn from_call(call: &Call, _: &str) -> Result<Self, String> {
        let label = call.args.get("__window").and_then(Value::as_str).unwrap_or("main");
        crate::Manager::get_webview_window(&call.app, label).ok_or_else(|| format!("no window {label}"))
    }
}

impl<T> CommandArg for Channel<T> {
    fn from_call(call: &Call, _: &str) -> Result<Self, String> {
        let send = call.channel.clone().unwrap_or_else(|| Arc::new(|_| {}));
        Ok(Channel(send, std::marker::PhantomData))
    }
}

impl<T: DeserializeOwned> CommandArg for T {
    fn from_call(call: &Call, name: &str) -> Result<Self, String> {
        let v = call.args.get(name).cloned().unwrap_or(Value::Null);
        serde_json::from_value(v).map_err(|e| format!("{name}: {e}"))
    }
}

/// Sends events back to whoever called a command.
pub struct Channel<T>(Arc<dyn Fn(Value) + Send + Sync>, std::marker::PhantomData<fn(T)>);

impl<T> Clone for Channel<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), std::marker::PhantomData)
    }
}

impl<T: Serialize> Channel<T> {
    pub fn send(&self, v: T) -> crate::Result<()> {
        (self.0)(serde_json::to_value(v).map_err(|e| crate::Error(e.to_string()))?);
        Ok(())
    }
}
