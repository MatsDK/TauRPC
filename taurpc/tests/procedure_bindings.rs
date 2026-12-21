//! What the exporter renders for reserved arguments, `Result` returns, channels and
//! sync procedures, which the procedure metadata has to get right for the bindings.

use tauri::ipc::Channel;
use tauri::{AppHandle, Runtime, Window};
use taurpc::{ErrorHandlingMode, Exportable};

#[taurpc::procedures]
trait Api {
    async fn with_app_handle(app_handle: AppHandle<impl Runtime>, value: u8);

    async fn tagged_window<R: Runtime>(#[window] win: Window<R>, value: u8);

    async fn fallible(fail: bool) -> Result<u8, String>;

    async fn progress(on_progress: Channel<u8>);

    fn sync_result(fail: bool) -> Result<String, String>;
}

#[derive(Clone)]
struct ApiImpl;

#[taurpc::resolvers]
impl Api for ApiImpl {
    async fn with_app_handle(self, _app_handle: AppHandle<impl Runtime>, _value: u8) {}

    async fn tagged_window<R: Runtime>(self, _win: Window<R>, _value: u8) {}

    async fn fallible(self, fail: bool) -> Result<u8, String> {
        if fail { Err("failed".into()) } else { Ok(1) }
    }

    async fn progress(self, _on_progress: Channel<u8>) {}

    fn sync_result(self, fail: bool) -> Result<String, String> {
        if fail {
            Err("failed".into())
        } else {
            Ok("ok".into())
        }
    }
}

fn export(error_handling: ErrorHandlingMode, file: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(file);
    taurpc::Exporter::new()
        .error_handling(error_handling)
        .export(&ApiImpl.into_handler(), &path)
        .unwrap();
    let bindings = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    bindings
}

#[test]
fn reserved_arguments_are_left_out() {
    let (_, procedures, args_map) = ApiImpl.into_handler().generate_types();

    for name in ["with_app_handle", "tagged_window"] {
        let procedure = procedures[""]
            .iter()
            .find(|procedure| procedure.function.name() == name)
            .unwrap();
        let args = procedure
            .function
            .args()
            .iter()
            .map(|(name, _)| name.as_ref())
            .collect::<Vec<_>>();
        assert_eq!(args, ["value"], "{name}");
    }

    assert_eq!(
        args_map[""],
        concat!(
            r#"{"fallible":["fail"],"progress":["on_progress"],"sync_result":["fail"],"#,
            r#""tagged_window":["value"],"with_app_handle":["value"]}"#
        )
    );
}

#[test]
fn result_mode_wraps_result_returns() {
    let bindings = export(ErrorHandlingMode::Result, "result-mode.ts");

    for expected in [
        "fallible: (fail: boolean) => Promise<TauRpcResult<number, string>>",
        "sync_result: (fail: boolean) => Promise<TauRpcResult<string, string>>",
        "progress: (onProgress: (response: number) => void) => Promise<void>",
        "with_app_handle: (value: number) => Promise<void>",
        "tagged_window: (value: number) => Promise<void>",
        r#""fallible":true"#,
        r#""sync_result":true"#,
        r#""progress":false"#,
        r#"errorHandling: "result""#,
    ] {
        assert!(
            bindings.contains(expected),
            "missing `{expected}` in:\n{bindings}"
        );
    }
}

#[test]
fn throw_mode_returns_the_ok_type() {
    let bindings = export(ErrorHandlingMode::Throw, "throw-mode.ts");

    for expected in [
        "fallible: (fail: boolean) => Promise<number>",
        "sync_result: (fail: boolean) => Promise<string>",
    ] {
        assert!(
            bindings.contains(expected),
            "missing `{expected}` in:\n{bindings}"
        );
    }
    assert!(!bindings.contains("TauRpcResult<number"), "{bindings}");
}
