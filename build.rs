fn main() {
    #[cfg(windows)]
    {
        winres::WindowsResource::new().set_icon("assets/icon.ico").compile().unwrap();
        // GNU toolchain: the .a archive is dropped by the linker (nothing references it), so link the object directly.
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            println!("cargo:rustc-link-arg-bins={}/resource.o", std::env::var("OUT_DIR").unwrap());
        }
    }
}
