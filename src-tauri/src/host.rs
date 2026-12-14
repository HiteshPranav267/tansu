//! What the backend needs from the program around it: shared state, events to
//! the frontend, and a place to run slow work.
//!
//! On a computer that is Tauri. The phone app has no Tauri (it can't be built
//! for iOS without a Mac), so there the same few names are provided here and
//! the commands compile unchanged.

#[cfg(feature = "desktop")]
pub use tauri::{AppHandle, Emitter, Manager, State};

#[cfg(not(feature = "desktop"))]
pub use phone::{AppHandle, Emitter, Manager, State};

use crate::error::{AppError, AppResult};

/// Raw bytes as a reply, without writing them out as a JSON list of numbers.
#[cfg(feature = "desktop")]
pub type Bytes = tauri::ipc::Response;
#[cfg(not(feature = "desktop"))]
pub type Bytes = phone::Bytes;

pub fn bytes(b: Vec<u8>) -> Bytes {
    #[cfg(feature = "desktop")]
    return tauri::ipc::Response::new(b);
    #[cfg(not(feature = "desktop"))]
    phone::Bytes(b)
}

/// Run slow work off the main thread, so the window keeps responding.
pub async fn background<T: Send + 'static>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    // The phone shells already make every call on a background thread.
    #[cfg(not(feature = "desktop"))]
    return work();
    #[cfg(feature = "desktop")]
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

/// For `map_err`: any error as an `AppError`.
pub fn other(e: impl std::fmt::Display) -> AppError {
    AppError::Other(e.to_string())
}

#[cfg(not(feature = "desktop"))]
mod phone {
    use std::collections::VecDeque;
    use std::ops::Deref;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    use serde::{Serialize, Serializer};
    use serde_json::{json, Value};

    use crate::state::AppState;

    /// Sent as `{"$bytes": "<base64>"}`; `bridge.ts` turns it back.
    pub struct Bytes(pub Vec<u8>);

    impl Serialize for Bytes {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            json!({ "$bytes": crate::base64::encode(&self.0) }).serialize(s)
        }
    }

    /// Shared app state borrowed for one command. `Deref` lets it be used as
    /// if it were the state itself, like Tauri's own `State`.
    pub struct State<'a, T>(&'a T);

    impl<T> Deref for State<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            self.0
        }
    }

    /// A cheap handle to the running app. `Arc` is a shared, counted pointer:
    /// cloning it copies the pointer, not the app.
    #[derive(Clone)]
    pub struct AppHandle(Arc<Shared>);

    struct Shared {
        state: AppState,
        events: Mutex<VecDeque<Value>>,
        arrived: Condvar,
    }

    /// Nobody reads events while the app is suspended; keep only so many.
    const MAX_EVENTS: usize = 1000;

    impl AppHandle {
        pub fn new(state: AppState) -> Self {
            Self(Arc::new(Shared {
                state,
                events: Mutex::default(),
                arrived: Condvar::new(),
            }))
        }

        /// Wait for events and take them: `[{event, payload}]`, or an empty
        /// list when nothing happened for `wait`.
        pub fn next_events(&self, wait: Duration) -> Vec<Value> {
            let guard = self.0.events.lock().unwrap_or_else(|e| e.into_inner());
            let (mut q, _) = self
                .0
                .arrived
                .wait_timeout_while(guard, wait, |q| q.is_empty())
                .unwrap_or_else(|e| e.into_inner());
            q.drain(..).collect()
        }
    }

    // Traits with the same names as Tauri's, so `use crate::host::{Emitter,
    // Manager}` works in both builds.
    pub trait Manager {
        /// `T` is only there so `state::<AppState>()` reads the same as with Tauri.
        fn state<T>(&self) -> State<'_, AppState>;
    }
    pub trait Emitter {
        fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) -> Result<(), String>;
    }

    impl Manager for AppHandle {
        fn state<T>(&self) -> State<'_, AppState> {
            State(&self.0.state)
        }
    }
    impl Emitter for AppHandle {
        fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) -> Result<(), String> {
            let payload = serde_json::to_value(payload).map_err(|e| e.to_string())?;
            let mut q = self.0.events.lock().unwrap_or_else(|e| e.into_inner());
            if q.len() == MAX_EVENTS {
                q.pop_front();
            }
            q.push_back(json!({ "event": event, "payload": payload }));
            self.0.arrived.notify_all();
            Ok(())
        }
    }
}
