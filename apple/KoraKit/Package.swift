// swift-tools-version: 6.0
import PackageDescription

// KoraFFI's header and module map and KoraKit's Generated/ sources are written
// by `python3 scripts/apple.py build`; never edit or commit them.
let package = Package(
    name: "KoraKit",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [.library(name: "KoraKit", targets: ["KoraKit"])],
    dependencies: [
        // kafkade's shared Keychain and file protection code, at the same
        // release as the Rust crates (spec 006, ADR-016, ADR-018).
        .package(url: "https://github.com/kafkade/kafkade-core", exact: "0.4.0"),
    ],
    targets: [
        .systemLibrary(name: "KoraFFI", path: "Sources/KoraFFI"),
        .target(
            name: "KoraKit",
            dependencies: [
                "KoraFFI",
                .product(name: "KafkadeKeychain", package: "kafkade-core"),
                .product(name: "KafkadeProtection", package: "kafkade-core"),
            ],
            linkerSettings: [
                .linkedLibrary("kora_ffi"),
                .linkedFramework("Security"),
                .linkedFramework("CoreFoundation"),
            ]
        ),
        // Test-only, never a product: runs the real LibraryLock and
        // LibraryVault in a second process for LibraryLockTests (D2, R24).
        .executableTarget(
            name: "KoraKitProbe",
            dependencies: [
                "KoraKit",
                .product(name: "KafkadeKeychain", package: "kafkade-core"),
            ]
        ),
        .testTarget(
            name: "KoraKitTests",
            dependencies: [
                "KoraKit",
                .product(name: "KafkadeKeychain", package: "kafkade-core"),
                .product(name: "KafkadeProtection", package: "kafkade-core"),
                .product(name: "KafkadeTestSupport", package: "kafkade-core"),
            ],
            resources: [.copy("Fixtures")]
        ),
    ],
    swiftLanguageModes: [.v6]
)
