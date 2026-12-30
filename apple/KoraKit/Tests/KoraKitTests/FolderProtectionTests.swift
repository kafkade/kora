import Foundation
import KafkadeProtection
import Testing
@testable import KoraKit

/// spec 006 data-model.md `Library folder.protection` and
/// `Library folder.excluded_from_backup`: fail closed (FR-013, research R18).
@Suite struct FolderProtectionTests {
    private let root = URL(fileURLWithPath: "/tmp/kora-protection/library", isDirectory: true)
    private var file: URL { root.appendingPathComponent("library.db") }

    private func entry(_ protection: FileProtection?, excluded: Bool = true) -> Inspection {
        Inspection(protection: protection, excludedFromBackup: excluded)
    }

    @Test func anEmptyOrRootlessReportIsUnreadable() {
        for platform in [FolderProtection.Platform.iPhone, .simulator, .mac] {
            #expect(FolderProtection.evaluate([:], root: root, platform: platform) == .unreadable)
            #expect(FolderProtection.evaluate([file: entry(nil)], root: root, platform: platform)
                == .unreadable)
        }
    }

    @Test func anyEntryNotExcludedIsNotHeld() {
        let report = [root: entry(.completeUntilFirstUserAuthentication),
                      file: entry(.completeUntilFirstUserAuthentication, excluded: false)]
        for platform in [FolderProtection.Platform.iPhone, .simulator, .mac] {
            #expect(FolderProtection.evaluate(report, root: root, platform: platform) == .notHeld)
        }
    }

    @Test func anIPhoneNeedsTheClassOnEveryEntry() {
        let good = FileProtection.completeUntilFirstUserAuthentication
        #expect(FolderProtection.evaluate([root: entry(good), file: entry(good)], root: root,
                                          platform: .iPhone) == .held)
        for wrong: FileProtection? in [nil, .complete, .completeUnlessOpen] {
            #expect(FolderProtection.evaluate([root: entry(good), file: entry(wrong)], root: root,
                                              platform: .iPhone) == .notHeld)
        }
    }

    @Test func theMacAndTheSimulatorAcceptAnUnreportedClass() {
        // On the Simulator this is recorded apart: never device evidence.
        let report = [root: entry(nil), file: entry(nil)]
        #expect(FolderProtection.evaluate(report, root: root, platform: .mac) == .held)
        #expect(FolderProtection.evaluate(report, root: root, platform: .simulator) == .held)
    }

    @Test func checkAndApplyOnThisDevice() throws {
        let base = TemporaryRoot()
        let folder = base.url.appendingPathComponent("library", isDirectory: true)
        let protection = FolderProtection()
        #expect(protection.check(folder) == .noFolder)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data("x".utf8).write(to: folder.appendingPathComponent("library.db"))
        #if os(macOS) || targetEnvironment(simulator)
        #expect(protection.check(folder) == .notHeld)
        #expect(protection.apply(folder))
        #expect(protection.check(folder) == .held)
        #endif
    }
}
