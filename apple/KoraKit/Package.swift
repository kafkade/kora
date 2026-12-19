// swift-tools-version: 6.0
import PackageDescription

// KoraFFI's header and module map and KoraKit's Generated/ sources are written
// by `python3 scripts/apple.py build`; never edit or commit them.
let package = Package(
    name: "KoraKit",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [.library(name: "KoraKit", targets: ["KoraKit"])],
    targets: [
        .systemLibrary(name: "KoraFFI", path: "Sources/KoraFFI"),
        .target(
            name: "KoraKit",
            dependencies: ["KoraFFI"],
            linkerSettings: [.linkedLibrary("kora_ffi")]
        ),
        .testTarget(
            name: "KoraKitTests",
            dependencies: ["KoraKit"],
            resources: [.copy("Fixtures")]
        ),
    ],
    swiftLanguageModes: [.v6]
)
