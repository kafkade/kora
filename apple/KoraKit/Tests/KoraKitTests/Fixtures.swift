import Foundation
import Testing

/// Reads a `kora-feed` fixture copied into the test bundle by `scripts/apple.py build`.
func fixture(_ file: String) throws -> Data {
    let name = (file as NSString).deletingPathExtension
    let ext = (file as NSString).pathExtension
    let url = try #require(
        Bundle.module.url(forResource: name, withExtension: ext, subdirectory: "Fixtures"),
        "missing fixture \(file); run python3 scripts/apple.py build"
    )
    return try Data(contentsOf: url)
}
