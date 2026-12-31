//! The apps version is the OS version (builder/asimaos.conf ASIMAOS_VERSION, passed as
//! ASIMAOS_APPS_VERSION by builder/apps-build.sh); the same value the OS apps show.
fn main() {
    println!("cargo:rerun-if-env-changed=ASIMAOS_APPS_VERSION");
    let v = std::env::var("ASIMAOS_APPS_VERSION").unwrap_or_default();
    let v = if v.is_empty() { "dev".to_string() } else { v };
    println!("cargo:rustc-env=ASIMAOS_APPS_VERSION={v}");
}
