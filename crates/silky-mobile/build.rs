fn main() {
    // The sound library (Oboe, through cpal) is C++: link the NDK's C++
    // runtime into the app's library, so nothing else has to be shipped.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-lib=c++_static");
        println!("cargo:rustc-link-lib=c++abi");
    }
}
