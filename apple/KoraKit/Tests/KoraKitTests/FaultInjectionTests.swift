import Foundation
import Testing
@testable import KoraKit

/// FR-009: a Rust panic reaches Swift as an error, and the boundary keeps
/// working afterwards. The sentinel only panics in Debug libraries built with
/// the `fault-injection` feature, which is what tests link (research R3).
@Test func panicBecomesInternalFaultAndNextCallSucceeds() throws {
    let sentinel = Data("kora:fault-injection:panic".utf8)
    let feed = try fixture("rss_mixed.xml")
    for _ in 0..<3 {
        #expect(KoraBoundary.readPreview(sentinel).failure == .internalFault)
        #expect(try KoraBoundary.readPreview(feed).get().episodes.count == 2)
    }
}
