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

    /// Spec 008 FR-006: unreadable comes from the inspector, not an empty report.
    @Test func anUnreadableFolderIsReportedByTheInspector() {
        for reason: Unreadable in [.missing, .notAFolder, .failed(13)] {
            for platform in [FolderProtection.Platform.iPhone, .simulator, .mac] {
                #expect(FolderProtection.evaluate(.unreadable(reason), root: root,
                                                  platform: platform) == .unreadable)
            }
        }
    }

    @Test func anEmptyOrRootlessReportIsUnreadable() {
        for platform in [FolderProtection.Platform.iPhone, .simulator, .mac] {
            #expect(FolderProtection.evaluate(.inspected([:]), root: root, platform: platform) == .unreadable)
            #expect(FolderProtection.evaluate(.inspected([file: entry(nil)]), root: root, platform: platform)
                == .unreadable)
        }
    }

    @Test func anyEntryNotExcludedIsNotHeld() {
        let report = [root: entry(.completeUntilFirstUserAuthentication),
                      file: entry(.completeUntilFirstUserAuthentication, excluded: false)]
        for platform in [FolderProtection.Platform.iPhone, .simulator, .mac] {
            #expect(FolderProtection.evaluate(.inspected(report), root: root, platform: platform) == .notHeld)
        }
    }

    @Test func anIPhoneNeedsTheClassOnEveryEntry() {
        let good = FileProtection.completeUntilFirstUserAuthentication
        #expect(FolderProtection.evaluate(.inspected([root: entry(good), file: entry(good)]), root: root,
                                          platform: .iPhone) == .held)
        for wrong: FileProtection? in [nil, .complete, .completeUnlessOpen] {
            #expect(FolderProtection.evaluate(.inspected([root: entry(good), file: entry(wrong)]), root: root,
                                              platform: .iPhone) == .notHeld)
        }
    }

    @Test func theMacAndTheSimulatorAcceptAnUnreportedClass() {
        // On the Simulator this is recorded apart: never device evidence.
        let report = [root: entry(nil), file: entry(nil)]
        #expect(FolderProtection.evaluate(.inspected(report), root: root, platform: .mac) == .held)
        #expect(FolderProtection.evaluate(.inspected(report), root: root, platform: .simulator) == .held)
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
        // A file the store creates later, such as the lease's (spec 008
        // research R4), is held too.
        try Data().write(to: folder.appendingPathComponent("library.db.lease"))
        #expect(protection.check(folder) == .held)
        #endif
    }
}
