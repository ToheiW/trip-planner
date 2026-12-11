fn main() {
    println!("cargo:rerun-if-changed=native/mapkit_macos.m");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("native/mapkit_macos.m")
            .flag("-fobjc-arc")
            .flag("-Wno-deprecated-declarations")
            .compile("trip_planner_mapkit");

        println!("cargo:rustc-link-lib=framework=MapKit");
        println!("cargo:rustc-link-lib=framework=CoreLocation");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
}
