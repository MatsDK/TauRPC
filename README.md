# TauRPC

[![](https://img.shields.io/npm/v/taurpc)](https://www.npmjs.com/package/taurpc) [![](https://img.shields.io/crates/v/taurpc)](https://crates.io/crates/taurpc) [![](https://img.shields.io/docsrs/taurpc)](https://docs.rs/taurpc/) ![](https://img.shields.io/crates/l/taurpc)

This package is a Tauri extension to give you a fully-typed IPC layer for [Tauri commands](https://v2.tauri.app/develop/calling-rust/#commands) and [events](https://v2.tauri.app/develop/calling-rust/#event-system).

The TS types corresponding to your pre-defined Rust backend API are generated on runtime, after which they can be used to call the backend from your TypeScript frontend framework of choice. This crate provides typesafe bidirectional IPC communication between the Rust backend and TypeScript frontend.
[Specta](https://github.com/oscartbeaumont/specta) is used under the hood for the type-generation. The trait-based API structure was inspired by [tarpc](https://github.com/google/tarpc).

# Usage🔧

First, add the following crates to your `Cargo.toml`:

```toml
# src-tauri/Cargo.toml

[dependencies]
taurpc = "0.9.0"

specta = { version = "=2.0.0-rc.29", features = ["derive"] }
tokio = { version = "1", features = ["full"] }
```

`specta-typescript` is optional, see [Typescript export configuration](https://github.com/MatsDK/TauRPC/#typescript-export-configuration) for when you need it.

Then, declare and implement your IPC methods and resolvers. If you want to use your API for Tauri's events, you don't have to implement the resolvers, go to [Calling the frontend](https://github.com/MatsDK/TauRPC/#calling-the-frontend)

```rust
// src-tauri/src/main.rs

#[taurpc::procedures]
trait Api {
    async fn hello_world();
}

#[derive(Clone)]
struct ApiImpl;

#[taurpc::resolvers]
impl Api for ApiImpl {
    async fn hello_world(self) {
        println!("Hello world");
    }
}

#[tokio::main]
async fn main() {
    let api_handler = ApiImpl.into_handler();

    #[cfg(debug_assertions)]
    taurpc::Exporter::new()
        .export(&api_handler, "../src/bindings.ts")
        .unwrap();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(taurpc::create_ipc_handler(api_handler))
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

The `#[taurpc::procedures]` trait will generate everything necessary for handling calls. To generate and export TypeScript bindings, use the `taurpc::Exporter` builder. Usually, you only want to generate bindings in debug builds, so you wrap it in `#[cfg(debug_assertions)]`.
Once you start your application (e.g. by running `pnpm tauri dev`), the TS types will be generated at the specified path.

Then on the frontend install the taurpc package.

```bash
pnpm install taurpc
```

Now on the frontend you import the proxy creator from the generated file. With these types a typesafe proxy is generated that you can use to invoke commands and listen for events.

```typescript
import { createTauRPCProxy } from '../bindings.ts'

const taurpc = createTauRPCProxy()
await taurpc.hello_world()
```

If the types are not picked up by the LSP, you may have to restart TypeScript to reload the types.

You can find a complete example (using Svelte) [here](https://github.com/MatsDK/TauRPC/tree/main/example).

# Using structs

If you want to use structs for the inputs/outputs of procedures, you should always add `#[taurpc::ipc_type]` to make sure the corresponding ts types are generated. This make will derive serde `Serialize` and `Deserialize`, `Clone` and `specta::Type`.

```rust
#[taurpc::ipc_type]
// #[derive(serde::Serialize, serde::Deserialize, specta::Type, Clone)]
struct User {
    user_id: u32,
    first_name: String,
    last_name: String,
}

#[taurpc::procedures]
trait Api {
    async fn get_user() -> User;
}
```

# Accessing managed state

To share some state between procedures, you can add fields on the API implementation struct. If the state requires to be mutable, you need to use a container that enables interior mutability, like a [Mutex](https://doc.rust-lang.org/std/sync/struct.Mutex.html).

You can use the `window`, `app_handle` and `webview_window` arguments just like with Tauri's commands. [Tauri docs](https://v2.tauri.app/develop/calling-rust/#accessing-the-webviewwindow-in-commands)

```rust
// src-tauri/src/main.rs

use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::{Manager, Runtime, State, Window};

type MyState = Arc<Mutex<String>>;

#[taurpc::procedures]
trait Api {
    async fn with_state();

    async fn with_window<R: Runtime>(window: Window<R>);
}

#[derive(Clone)]
struct ApiImpl {
    state: MyState
};

#[taurpc::resolvers]
impl Api for ApiImpl {
    async fn with_state(self) {
        // ... 
        // let state = self.state.lock().await;
        // ... 
    }

    async fn with_window<R: Runtime>(self, window: Window<R>) {
        // ...
    }
}

#[tokio::main]
async fn main() {
    tauri::Builder::default()
        .invoke_handler(taurpc::create_ipc_handler(
            ApiImpl {
                state: Arc::new(Mutex::new("state".to_string())),
            }
            .into_handler(),
        ))
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

# Custom error handling

You can return a `Result<T, E>` to return an error if the procedure fails. By default, this keeps TauRPC's current behavior: promises reject on error and throw on the frontend.
If you're working with error types from Rust's std library, they will probably not implement `serde::Serialize` which is required for anything that is returned in the procedure.
In simple scenarios you can use `map_err` to convert these errors to `String`s. For more complex scenarios, you can create your own error type that implements `serde::Serialize`.
You can find an example using [thiserror](https://github.com/dtolnay/thiserror) [here](https://github.com/MatsDK/TauRPC/blob/main/example/src-tauri/src/main.rs).
You can also find more information about this in the [Tauri guides](https://v2.tauri.app/develop/calling-rust/#error-handling).

If you want type-safe errors on the frontend, you can opt in globally on the exporter:

```rust
#[cfg(debug_assertions)]
taurpc::Exporter::new()
    .error_handling(taurpc::ErrorHandlingMode::Result)
    .export(&router, "../src/bindings.ts")
    .unwrap();
```

In this mode, procedures returning `Result<T, E>` are typed as:

```ts
Promise<{ status: 'ok'; data: T } | { status: 'error'; error: E }>
```

You can also provide a custom `typedError` runtime implementation:

```rust
const TYPED_ERROR_IMPL: &str = r#"async function typedError(result) {
  try {
    return { status: "ok", data: await result };
  } catch (e) {
    if (e instanceof Error) throw e;
    return { status: "error", error: e };
  }
}"#;

#[cfg(debug_assertions)]
taurpc::Exporter::new()
    .error_handling(taurpc::ErrorHandlingMode::Result)
    .typed_error_impl(TYPED_ERROR_IMPL)
    .export(&router, "../src/bindings.ts")
    .unwrap();
```

# Sync methods

Methods are `async` by default, but you can also declare them without `async`. Sync methods respond inline instead of spawning on tauri's async runtime, the same way tauri handles non-async commands, which makes them a good fit for quick CPU-only procedures.

```rust
#[taurpc::procedures]
trait Api {
    fn sync_method() -> String;

    async fn async_method() -> String;
}

#[derive(Clone)]
struct ApiImpl;

#[taurpc::resolvers]
impl Api for ApiImpl {
    fn sync_method(self) -> String {
        "sync response".to_string()
    }

    async fn async_method(self) -> String {
        "async response".to_string()
    }
}
```

On the frontend nothing changes, the generated client still returns a `Promise`. Sync methods run on the thread that receives the request, so anything slow or blocking should stay `async`, see the [Tauri guides](https://v2.tauri.app/develop/calling-rust/#async-commands) for more details.

# Extra options for procedures

Inside your procedures trait you can add attributes to the defined methods. This can be used to ignore or rename a method. Renaming will change the name of the procedure on the frontend.

```rust
#[taurpc::procedures]
trait Api {
    // #[taurpc(skip)]
    #[taurpc(alias = "_hello_world_")]
    async fn hello_world();
}
```

# Routing

It is possible to define all your commands and events inside a single procedures trait, but this can quickly get cluttered. By using the `Router` struct you can create nested commands and events,
that you can call using a proxy TypeScript client.

The path of the procedures trait is set by using the `path` attribute on `#[taurpc::procedures(path = "")]`, then you can create an empty router and use the `merge` method to add handlers to the router.
You can only have 1 trait without a path specified, this will be the root. Finally instead of using `taurpc::create_ipc_handler()`, you should just call `into_handler()` on the router.

```rust
// Root procedures
#[taurpc::procedures]
trait Api {
    async fn hello_world();
}

#[derive(Clone)]
struct ApiImpl;

#[taurpc::resolvers]
impl Api for ApiImpl {
    async fn hello_world(self) {
        println!("Hello world");
    }
}

// Nested procedures, you can also do this (path = "api.events.users")
#[taurpc::procedures(path = "events")]
trait Events {
    #[taurpc(event)]
    async fn event();
}

#[derive(Clone)]
struct EventsImpl;

#[taurpc::resolvers]
impl Events for EventsImpl {}

#[tokio::main]
async fn main() {
    let router = taurpc::Router::new()
        .merge(ApiImpl.into_handler())
        .merge(EventsImpl.into_handler());

    #[cfg(debug_assertions)]
    taurpc::Exporter::new()
        .export(&router, "../src/bindings.ts")
        .unwrap();

    tauri::Builder::default()
        .invoke_handler(router.into_handler())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

Now on the frontend you can use the proxy client.

```typescript
// Call `hello_world` on the root layer
await taurpc.hello_world()

// Listen for `event` on the `events` layer
const unlisten = await taurpc.events.event.on(() => {
  console.log('Hello World!')
})
```

# Typescript export configuration

You can specify a custom `specta_typescript` configuration on `taurpc::Exporter`. These options will overwrite `Specta`'s defaults.
All available options can be found in [specta_typescript's docs](https://docs.rs/specta-typescript/0.0.16/specta_typescript/struct.Typescript.html).

```rust
#[cfg(debug_assertions)]
taurpc::Exporter::new()
    .ts_config(
        taurpc::Typescript::default()
            .header("// My custom header")
    )
    .export(&router, "../src/bindings.ts")
    .unwrap();
```

`taurpc::Typescript` is re-exported from `specta_typescript`, so you don't need to install it for this. If an option takes another type from `specta_typescript`, add it to your `Cargo.toml` with the exact version TauRPC uses, otherwise the types won't match:

```toml
specta-typescript = "0.0.16"
```

TauRPC currently exports Rust bigint-like integers (`i64`, `u64`, `i128`, `u128`, `isize`, `usize`) as TypeScript `number` values. This keeps the generated bindings simple, but values outside JavaScript's safe integer range can lose precision.

# Calling the frontend

Trigger [events](https://v2.tauri.app/develop/calling-rust/#event-system) on your TypeScript frontend from your Rust backend with a fully-typed experience.
The `#[taurpc::procedures]` macro also generates a struct that you can use to trigger the events, this means you can define the event types the same way you define the procedures.

First start by declaring the API structure, by default the event trigger struct will be identified by `TauRpc{trait_ident}EventTrigger`. If you want to change this, you can add an attribute to do this, `#[taurpc::procedures(event_trigger = ApiEventTrigger)]`.
For more details you can look at the [example](https://github.com/MatsDK/TauRPC/blob/main/example/src-tauri/src/main.rs).

You should add the `#[taurpc(event)]` attribute to your events. If you do this, you will not have to implement the corresponding resolver.

```rust
// src-tauri/src/main.rs

#[taurpc::procedures(event_trigger = ApiEventTrigger)]
trait Api {
    #[taurpc(event)]
    async fn hello_world();
}

#[derive(Clone)]
struct ApiImpl;

#[taurpc::resolvers]
impl Api for ApiImpl {}

#[tokio::main]
async fn main() {
    tauri::Builder::default()
        .invoke_handler(taurpc::create_ipc_handler(ApiImpl.into_handler()))
        .setup(|app| {
            let trigger = ApiEventTrigger::new(app.handle());
            trigger.hello_world()?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

Then, on the frontend you can listen for the events with types:

```typescript
const unlisten = await taurpc.hello_world.on(() => {
  console.log('Hello World!')
})

// Run this inside a cleanup function, for example within useEffect in React and onDestroy in Svelte
unlisten()
```

## Sending an event to a specific window

By default, events are emitted to all windows. If you want to send an event to a specific window by label, you can do the following:

```rust
use taurpc::Windows;

trigger.send_to(Windows::One("main".to_string())).hello_world()?;
// Options:
//   - Windows::All (default)
//   - Windows::One(String)
//   - Windows::N(Vec<String>)
```

# Using channels

TauRPC will also generate types if you are using [Tauri Channels](https://v2.tauri.app/develop/calling-frontend/#channels).
On the frontend you will be able to pass a typed callback function to your command.

```rust
#[taurpc::ipc_type]
struct Update {
    progress: u8,
}

#[taurpc::procedures]
trait Api {
    async fn update(on_event: Channel<Update>);
}

#[derive(Clone)]
struct ApiImpl;

#[taurpc::resolvers]
impl Api for ApiImpl {
    async fn update(self, on_event: Channel<Update>) {
        for progress in [15, 20, 35, 50, 90] {
            on_event.send(Update { progress }).unwrap();
        }
    }
}
```

Calling the command:

```typescript
let taurpc = createTauRPCProxy()
await taurpc.update((update) => {
  console.log(update.progress)
})
```

# Features

- [x] Basic inputs
- [x] Struct inputs
- [x] Sharing state
  - [ ] Use Tauri's managed state?
- [x] Renaming methods
- [x] Nested routes
- [x] Merging routers
- [x] Custom error handling
- [x] Typed outputs
- [x] Async methods - [async traits👀](https://blog.rust-lang.org/inside-rust/2023/05/03/stabilizing-async-fn-in-trait.html)
  - [x] Allow sync methods
- [x] Calling the frontend
- [x] Renaming event trigger struct
- [x] Send event to specific window
- [ ] React/Svelte handlers
