// swift-tools-version: 6.0
import PackageDescription

// The trust lab's Swift side (spec 003): the generated lab bindings plus the
// Keychain and CloudKit adapters. KoraTrustLabFFI's header and module map and
// KoraTrustLabKit's Generated/ sources are written by
// `python3 scripts/apple.py lab`; never edit or commit them.
let package = Package(
    name: "KoraTrustLabKit",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [.library(name: "KoraTrustLabKit", targets: ["KoraTrustLabKit"])],
    targets: [
        .systemLibrary(name: "KoraTrustLabFFI", path: "Sources/KoraTrustLabFFI"),
        .target(
            name: "KoraTrustLabKit",
            dependencies: ["KoraTrustLabFFI"],
            linkerSettings: [
                .linkedLibrary("kora_trust_lab"),
                // SQLCipher on CommonCrypto (research R1).
                .linkedFramework("Security"),
                .linkedFramework("CoreFoundation"),
            ]
        ),
    ],
    swiftLanguageModes: [.v6]
)
