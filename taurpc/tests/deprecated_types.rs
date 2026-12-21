//! A procedure that takes or returns a deprecated type must not make the macro's
//! generated code trip `deprecated`. The only allowed uses are the user's own.
#![deny(deprecated)]

#[deprecated]
#[taurpc::ipc_type]
struct OldUser {
    name: String,
}

#[taurpc::procedures]
trait Api {
    #[allow(deprecated)]
    async fn rename(user: OldUser) -> OldUser;
}

#[derive(Clone)]
struct ApiImpl;

#[taurpc::resolvers]
impl Api for ApiImpl {
    #[allow(deprecated)]
    async fn rename(self, user: OldUser) -> OldUser {
        user
    }
}

#[test]
fn deprecated_types_compile_under_deny_deprecated() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("deprecated.ts");
    taurpc::Exporter::new()
        .export(&ApiImpl.into_handler(), &path)
        .unwrap();
    let bindings = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(
        bindings.contains("rename: (user: OldUser) => Promise<OldUser>"),
        "{bindings}"
    );
}
