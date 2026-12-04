fn main() {
    println!("cargo:rerun-if-changed=native/macos_l2cap.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("native/macos_l2cap.m")
            .flag("-fobjc-arc")
            .compile("openpulse_classic");
        for framework in ["IOBluetooth", "Foundation", "CoreFoundation"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
