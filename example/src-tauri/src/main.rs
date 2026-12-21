// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{sync::Arc, time::Duration};
use tauri::{AppHandle, EventTarget, Manager, Runtime, WebviewWindow, Window, ipc::Channel};
pub mod error_router;
use error_router::{Error, ErrorTestingApi};
use tokio::{
    sync::{Mutex, oneshot},
    time::sleep,
};

#[doc = "Doc comments are also generated"]
#[taurpc::ipc_type]
// #[derive(serde::Serialize, serde::Deserialize, specta::Type, Clone)]
struct User {
    /// The user's id
    uid: i32,
    /// The user's first name
    first_name: String,
    /// The user's last name
    last_name: String,
}

// create the error type that represents all errors possible in our program

#[taurpc::ipc_type]
struct Update {
    progress: u8,
}

#[taurpc::ipc_type]
struct PhaseSpecificRename {
    #[serde(rename(serialize = "serialized_value", deserialize = "deserialized_value"))]
    value: String,
}

#[deprecated]
#[taurpc::ipc_type]
struct OldUser {
    name: String,
}

// #[taurpc::procedures(event_trigger = ApiEventTrigger)]
#[taurpc::procedures(event_trigger = ApiEventTrigger)]
trait Api {
    /// Update the state
    async fn update_state(app_handle: AppHandle<impl Runtime>, new_value: String);

    #[doc = "Get window"]
    async fn get_window<R: Runtime>(window: Window<R>);

    async fn get_webview_window<R: Runtime>(webview_window: WebviewWindow<R>);

    async fn get_app_handle<R: Runtime>(app_handle: AppHandle<R>);

    async fn test_io(_user: User) -> User;

    async fn test_option() -> Option<()>;

    /// test result
    async fn test_result(user: User) -> Result<User, Error>;

    /// Sync methods respond inline, without spawning on the async runtime
    fn test_sync(input: String) -> String;

    // #[taurpc(skip)]
    async fn with_sleep();

    #[taurpc(alias = "method_with_alias")]
    async fn with_alias();

    #[taurpc(event)]
    async fn ev(updated_value: String);

    async fn vec_test(arg: Vec<String>);

    async fn multiple_args(arg: Vec<String>, arg2: String);

    async fn test_bigint(num: i64) -> i64;

    async fn with_channel(on_event: Channel<Update>);

    /// Phase specific renames
    /// Different name for serialize and deserialize
    async fn phase_specific_rename(input: PhaseSpecificRename) -> PhaseSpecificRename;

    #[allow(deprecated)]
    async fn deprecated_arg(user: OldUser) -> String;
}

#[derive(Clone)]
struct ApiImpl {
    state: GlobalState,
}

#[taurpc::resolvers]
impl Api for ApiImpl {
    async fn update_state(self, app_handle: AppHandle<impl Runtime>, new_value: String) {
        let mut data = self.state.lock().await;
        println!("Before {:?}", data);
        *data = new_value;
        println!("After {:?}", data);

        let uppercase = data.to_uppercase();

        TauRpcEventsEventTrigger::new(app_handle)
            .state_changed(uppercase)
            .unwrap();
    }

    async fn get_window<R: Runtime>(self, window: Window<R>) {
        println!("Window: {}", window.label());
    }

    async fn get_webview_window<R: Runtime>(self, webview_window: WebviewWindow<R>) {
        println!("WebviewWindow: {}", webview_window.label());
    }

    async fn get_app_handle<R: Runtime>(self, app_handle: AppHandle<R>) {
        println!(
            "App Handle: {:?}, {:?}",
            app_handle.path().app_config_dir(),
            app_handle.package_info()
        );
    }

    async fn test_io(self, user: User) -> User {
        user
    }

    async fn test_option(self) -> Option<()> {
        Some(())
    }

    async fn test_result(self, user: User) -> Result<User, Error> {
        Err(Error::Other("Some error message".to_string()))
        // Ok(user)
    }

    fn test_sync(self, input: String) -> String {
        input.to_uppercase()
    }

    async fn with_sleep(self) {
        sleep(Duration::from_millis(2000)).await;
    }

    async fn with_alias(self) {
        println!("method with alias called");
    }

    async fn vec_test(self, _arg: Vec<String>) {}

    async fn multiple_args(self, _arg: Vec<String>, _arg2: String) {}

    async fn test_bigint(self, num: i64) -> i64 {
        num
    }

    async fn with_channel(self, on_event: Channel<Update>) {
        for progress in [15, 20, 35, 50, 90] {
            on_event.send(Update { progress }).unwrap();
        }
    }

    async fn phase_specific_rename(self, input: PhaseSpecificRename) -> PhaseSpecificRename {
        input
    }

    #[allow(deprecated)]
    async fn deprecated_arg(self, user: OldUser) -> String {
        user.name
    }
}

#[taurpc::procedures(path = "events")]
trait Events {
    #[taurpc(event)]
    async fn test_ev();

    #[taurpc(event)]
    async fn state_changed(new_state: String);

    #[taurpc(event)]
    async fn vec_test(args: Vec<String>);

    #[taurpc(event)]
    async fn multiple_args(arg1: u16, arg2: Vec<String>);
}

#[derive(Clone)]
struct EventsImpl;

#[taurpc::resolvers]
impl Events for EventsImpl {}

#[taurpc::procedures(path = "api.ui")]
trait UiApi {
    async fn trigger();

    #[taurpc(event)]
    async fn test_ev();
}

#[derive(Clone)]
struct UiApiImpl;

#[taurpc::resolvers]
impl UiApi for UiApiImpl {
    async fn trigger(self) {
        println!("Trigger ui event")
    }
}

type GlobalState = Arc<Mutex<String>>;

#[tokio::main]
async fn main() {
    let (tx, rx) = oneshot::channel::<AppHandle>();

    tokio::spawn(async move {
        let app_handle = rx.await.unwrap();
        let events_trigger = TauRpcEventsEventTrigger::new(app_handle.clone());
        let ui_trigger = TauRpcUiApiEventTrigger::new(app_handle);

        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;

            events_trigger.vec_test(vec![String::from("test"), String::from("test2")])?;

            events_trigger
                .send_to(EventTarget::Any)
                .vec_test(vec![String::from("test"), String::from("test2")])?;

            events_trigger.multiple_args(0, vec![String::from("test"), String::from("test2")])?;

            events_trigger.test_ev()?;
            ui_trigger.test_ev()?;
        }

        #[allow(unreachable_code)]
        Ok::<(), tauri::Error>(())
    });

    let router = taurpc::Router::new()
        .merge(
            ApiImpl {
                state: Arc::new(Mutex::new("state".to_string())),
            }
            .into_handler(),
        )
        .merge(EventsImpl.into_handler())
        .merge(UiApiImpl.into_handler())
        .merge(error_router::ErrorTestingApiImpl.into_handler());

    #[cfg(debug_assertions)]
    taurpc::Exporter::new()
        .ts_config(specta_typescript::Typescript::default().header("// My header"))
        .error_handling(taurpc::ErrorHandlingMode::Result)
        .export(&router, "../src/lib/bindings.ts")
        .unwrap();

    // Without router
    // let handler = ApiImpl {
    //     state: Arc::new(Mutex::new("state".to_string())),
    // }
    // .into_handler();

    // #[cfg(debug_assertions)]
    // taurpc::Exporter::new()
    //     .export(&handler, "../src/lib/bindings.ts")
    //     .unwrap();

    // tauri::Builder::default()
    //     .plugin(tauri_plugin_shell::init())
    //     .invoke_handler(taurpc::create_ipc_handler(handler))
    //     .setup(|app| {
    //         tx.send(app.handle().clone()).unwrap();
    //         Ok(())
    //     })
    //     .run(tauri::generate_context!())
    //     .expect("error while running tauri application");

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(router.into_handler())
        .setup(|app| {
            #[cfg(debug_assertions)]
            app.get_webview_window("main").unwrap().open_devtools();

            tx.send(app.handle().clone()).unwrap();

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
