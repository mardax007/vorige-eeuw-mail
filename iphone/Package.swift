// swift-tools-version: 6.0

import Foundation
import PackageDescription

// The iPhone app (docs/iphone.md): a thin Swift shell around the Rust library, built in WSL with
// xtool. scripts/iphone.sh copies this folder to a build folder and puts next to it the Rust
// library and the Swift halves of Tauri and its plugins, taken from the crates Cargo downloaded.
let rust = Context.environment["VEM_RUST_LIB_DIR"] ?? "rust"
let plugins = ["barcode-scanner", "dialog", "notification", "opener"].map { "tauri-plugin-\($0)" }

let package = Package(
    name: "VemMail",
    platforms: [.iOS(.v16)],
    products: [
        .library(name: "VemMail", targets: ["VemMail"]),
    ],
    dependencies: [
        .package(name: "Tauri", path: ".tauri/tauri-api"),
    ] + plugins.map { .package(name: $0, path: "plugins/\($0)") },
    targets: [
        .target(
            name: "VemMail",
            dependencies: [
                .product(name: "Tauri", package: "Tauri"),
            ] + plugins.map { .product(name: $0, package: $0) },
            linkerSettings: [
                .unsafeFlags(["-L\(rust)"]),
                .linkedLibrary("vem_lib"),
                .linkedLibrary("resolv"),
                .linkedFramework("AVFoundation"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("QuartzCore"),
                .linkedFramework("QuickLook"),
                .linkedFramework("Security"),
                .linkedFramework("SystemConfiguration"),
                .linkedFramework("UIKit"),
                .linkedFramework("UserNotifications"),
                .linkedFramework("WebKit"),
            ]
        ),
    ],
    swiftLanguageModes: [.v5]
)
