const ICON: &str = "branding/icon.ico";
const PRODUCT: &str = "Rustbbo";

fn main() {
    println!("cargo:rerun-if-env-changed=CLIENT_ICON");
    println!("cargo:rerun-if-env-changed=CLIENT_NAME");
    let icon = std::env::var("CLIENT_ICON").unwrap_or_else(|_| ICON.into());
    let name = std::env::var("CLIENT_NAME").unwrap_or_else(|_| PRODUCT.into());
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon(&icon).set("FileDescription", &name).set("ProductName", &name);
        resource.compile().expect("embed icon");
    }
    if std::env::var("TARGET").as_deref() == Ok("i686-pc-windows-msvc") {
        println!("cargo:rustc-link-arg-bins=/LARGEADDRESSAWARE");
    }
}
