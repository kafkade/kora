import Foundation
import KafkadeKeychain
import KafkadeTestSupport
import Testing
@testable import KoraKit

/// spec 006 contracts/launch.md through `LibraryVault`, with real SQLCipher in
/// a temporary folder, the Keychain double and a fake protection.
@Suite struct LibraryVaultTests {
    private let feed = Data("""
        <?xml version="1.0"?><rss version="2.0"><channel><title>Vault Show</title>
        <item><title>One</title><guid>vault-1</guid>
        <enclosure url="https://example.com/1.mp3" type="audio/mpeg" length="1"/></item>
        </channel></rss>
        """.utf8)

    @Test func createsOnlyWhenNothingExists() async throws {
        let device = VaultDevice()
        let id: Data
        // The first launch's library is gone before the second launch: it holds
        // the library's lease while it lives (spec 008 FR-008).
        do {
            let (vault, outcome) = await device.launch()
            guard case let .opened(library, notices) = outcome else {
                Issue.record("the first launch didn't open: \(outcome)")
                return
            }
            #expect(notices.isEmpty)
            let pointer = try #require(device.pointer)
            #expect(pointer.kind == .created)
            #expect(!pointer.startedAgain)
            id = try #require(pointer.libraryId)
            #expect(device.key(id)?.count == 32)
            #expect(device.libraryFolders() == [try libraryFolderName(libraryId: id)])
            _ = try library.addShow(address: "https://example.com/feed.xml", bytes: feed)
            await vault.close()
        }

        // The second launch opens the same library with the same key.
        let key = device.key(id)
        let (again, reopened) = await device.launch()
        guard case let .opened(second, _) = reopened else {
            Issue.record("the second launch didn't open: \(reopened)")
            return
        }
        #expect(try second.shows().map(\.title) == ["Vault Show"])
        #expect(device.pointer?.libraryId == id)
        #expect(device.key(id) == key)
        #expect(device.libraryFolders().count == 1)
        await again.close()
    }

    @Test func firstLaunchOrder() async throws {
        let log = EventLog()
        let device = VaultDevice(log: log)
        let files = FaultyFiles(root: device.root.url, log: log)
        let vault = device.vault(files: files,
                                 keychain: LoggingKeychain(device.keychain, log: log))
        guard case .opened = await vault.open() else {
            Issue.record("the first launch didn't open")
            return
        }
        await vault.close()
        let events = log.all
        let expected = ["pointer creating", "makeFolder", "protection.apply", "protection.check",
                        "sync libraries", "keychain.save", "pointer created"]
        var position = events.startIndex
        for step in expected {
            guard let found = events[position...].firstIndex(where: { $0.hasPrefix(step) }) else {
                Issue.record("\(step) missing or out of order in \(events)")
                return
            }
            position = found + 1
        }
        // The pointer is durable before the folder is made, and again at the end.
        let creating = try #require(events.firstIndex(of: "pointer creating"))
        #expect(events[creating + 1] == "sync \(device.root.url.lastPathComponent)")
        #expect(events.last == "sync \(device.root.url.lastPathComponent)")
    }

    @Test func startsAgainWithTheNoticeUntilDismissed() async throws {
        let device = VaultDevice()
        let old = Data(repeating: 0x0d, count: 16)
        try device.writePointer(old, .created)
        // A15: a created pointer, but neither the library nor its key is here.
        let started: Data?
        // Each library is gone before the next launch (spec 008 FR-008).
        do {
            let (vault, outcome) = await device.launch()
            guard case let .opened(_, notices) = outcome else {
                Issue.record("didn't start again: \(outcome)")
                return
            }
            #expect(notices == [.startedAgain])
            let pointer = try #require(device.pointer)
            #expect(pointer.libraryId != old)
            #expect(pointer.startedAgain)
            started = pointer.libraryId
            await vault.close()
        }

        // startedAgainSurvivesAStop: closed before it was seen, it is shown again.
        do {
            let (second, again) = await device.launch()
            guard case let .opened(_, kept) = again else {
                Issue.record("didn't reopen: \(again)")
                return
            }
            #expect(kept == [.startedAgain])
            #expect(await second.dismissStartedAgain())
            #expect(device.pointer?.startedAgain == false)
            #expect(device.pointer?.libraryId == started)
            await second.close()
        }
        #expect(await device.launchAndClose() == [])
    }

    /// Spec 008 plan Revision 2: a folder kora once opened keeps the lease's
    /// empty file. With its library and key gone (A15), starting again removes
    /// that file and the folder while holding the lease, and makes a new one.
    @Test func startsAgainOverAFolderHoldingOnlyTheLease() async throws {
        let device = VaultDevice()
        let old = Data(repeating: 0x0d, count: 16)
        try device.writePointer(old, .created)
        let folder = try #require(device.location.folder(old))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try Data().write(to: folder.appendingPathComponent("library.db.lease"))
        let (vault, outcome) = await device.launch()
        guard case let .opened(_, notices) = outcome else {
            Issue.record("didn't start again: \(outcome)")
            return
        }
        #expect(notices == [.startedAgain])
        #expect(!FileManager.default.fileExists(atPath: folder.path), "the old folder is gone")
        #expect(device.libraryFolders().count == 1)
        await vault.close()
    }

    @Test func continuesAnUnfinishedCreationWithItsOwnKey() async throws {
        let device = VaultDevice()
        let id = Data(repeating: 0x18, count: 16)
        try device.writePointer(id, .creating)
        let folder = try #require(device.location.folder(id))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let key = Data(repeating: 0x42, count: 32)
        #expect(device.keychain.save(key, as: device.item(id), replacing: false) == .saved)

        // A18: the folder this device made, and the key item it saved.
        #expect(await device.launchAndClose() == [])
        #expect(device.pointer?.kind == .created)
        #expect(device.pointer?.libraryId == id)
        #expect(device.key(id) == key)
        let opened = try Library.open(folder: folder.path, key: key)
        #expect(try opened.shows().isEmpty)
    }

    @Test func continuesAnUnfinishedCreationWithANewKey() async throws {
        let device = VaultDevice()
        let id = Data(repeating: 0x19, count: 16)
        try device.writePointer(id, .creating)
        let folder = try #require(device.location.folder(id))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)

        // A19: the folder, but no key item.
        #expect(await device.launchAndClose() == [])
        #expect(device.pointer?.kind == .created)
        #expect(device.key(id)?.count == 32)
    }

    @Test func aRestoredCreatingPointerWithAKeyIsRefused() async throws {
        let device = VaultDevice()
        let id = Data(repeating: 0x20, count: 16)
        try device.writePointer(id, .creating)
        _ = device.keychain.save(Data(repeating: 1, count: 32), as: device.item(id),
                                 replacing: false)
        let before = device.snapshot(id)
        // A20: no folder, so the pointer came from a backup.
        let (vault, outcome) = await device.launch()
        guard case let .failed(failure) = outcome else {
            Issue.record("not refused: \(outcome)")
            return
        }
        #expect(failure == StartupFailure(phase: .refused, category: .libraryMissing))
        #expect(device.snapshot(id) == before)
        await vault.close()
    }

    @Test func waitsForUnlockAndReleasesTheLock() async throws {
        let device = VaultDevice()
        await device.launchAndClose()
        device.keychain.failNextRead(with: .notAvailableNow)
        let (vault, outcome) = await device.launch()
        guard case .waitingForUnlock = outcome else {
            Issue.record("didn't wait: \(outcome)")
            return
        }
        // The lock is free while waiting.
        let other = LibraryLock(file: device.location.lock)
        #expect((try? other.acquire(timeout: 0.1).get()) != nil)
        other.release()
        // Deciding again opens it.
        guard case .opened = await vault.open() else {
            Issue.record("didn't open after unlock")
            return
        }
        await vault.close()
        #if os(macOS)
        #expect(LibraryMessages.waitingForUnlock
            == "kora can't read its key yet. Try again after you sign in.")
        #else
        #expect(LibraryMessages.waitingForUnlock == "Unlock your iPhone to open your library.")
        #endif
    }

    @Test func finalizationFailureClosesBeforeHandOff() async throws {
        // Before the rename: the pointer stays `creating`; the next launch opens by A16.
        let device = VaultDevice()
        let files = FaultyFiles(root: device.root.url)
        files.fail(.replace, nth: 2)
        let (vault, outcome) = await device.launch(files: files)
        guard case let .failed(failure) = outcome else {
            Issue.record("handed over: \(outcome)")
            return
        }
        #expect(failure.phase == .creationFailed)
        #expect(device.pointer?.kind == .creating)
        await vault.close()
        #expect(await device.launchAndClose() == [])
        #expect(device.pointer?.kind == .created)

        // After the rename, before its folder sync: the next launch opens by A11.
        let second = VaultDevice()
        let syncs = FaultyFiles(root: second.root.url)
        // The creating pointer's sync, then step 2's root sync, then the created
        // pointer's sync and its one retry.
        syncs.fail(.syncRoot, nth: 3, times: 2)
        let (other, failed) = await second.launch(files: syncs)
        guard case let .failed(syncFailure) = failed else {
            Issue.record("handed over: \(failed)")
            return
        }
        #expect(syncFailure.phase == .creationFailed)
        #expect(second.pointer?.kind == .created)
        await other.close()
        #expect(await second.launchAndClose() == [])
    }

    @Test func markingCreatedFailsAsMaintenance() async throws {
        // A16 whose pointer can't be made `created`: maintenance_failed, and the
        // next launch opens it again by A16.
        let device = VaultDevice()
        let files = FaultyFiles(root: device.root.url)
        files.fail(.replace, nth: 2)
        let (made, _) = await device.launch(files: files)
        await made.close()
        #expect(device.pointer?.kind == .creating)
        let failing = FaultyFiles(root: device.root.url)
        failing.fail(.writeBeside)
        let (vault, outcome) = await device.launch(files: failing)
        guard case let .failed(failure) = outcome else {
            Issue.record("handed over: \(outcome)")
            return
        }
        #expect(failure == StartupFailure(phase: .maintenanceFailed, category: .failed))
        #expect(LibraryMessages.startup(failure).title
            == "kora opened your library but couldn't finish preparing it")
        await vault.close()
        #expect(await device.launchAndClose() == [])
        #expect(device.pointer?.kind == .created)
    }

    @Test func eachRefusalChangesNothing() async throws {
        let id = Data(repeating: 0x0a, count: 16)
        let cases: [(String, Refusal, (VaultDevice) async throws -> Void)] = [
            ("A1 unreadable pointer", .pointerUnreadable, { device in
                try FileManager.default.createDirectory(at: device.root.url,
                                                        withIntermediateDirectories: true)
                try Data("kora-library-pointer 1\nnot an id\n".utf8).write(to: device.location.pointer)
            }),
            ("A2 newer pointer", .newerKora, { device in
                try FileManager.default.createDirectory(at: device.root.url,
                                                        withIntermediateDirectories: true)
                try Data("kora-library-pointer 9\n".utf8).write(to: device.location.pointer)
            }),
            ("A5 library files without a pointer", .libraryWithoutPointer, { device in
                let folder = device.location.libraries.appendingPathComponent("somewhere")
                try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            }),
            ("A7 other names beside the library", .unexpectedFiles, { device in
                await device.launchAndClose()
                let id = try #require(device.pointer?.libraryId)
                let folder = try #require(device.location.folder(id))
                try Data("x".utf8).write(to: folder.appendingPathComponent("notes.txt"))
            }),
            ("A8 not protected", .notProtected, { device in
                await device.launchAndClose()
                device.protection.reportOnCheck(.notHeld)
            }),
            ("A10 wrong-length key", .keyUnreadable, { device in
                await device.launchAndClose()
                let id = try #require(device.pointer?.libraryId)
                _ = device.keychain.save(Data(repeating: 1, count: 31), as: device.item(id),
                                         replacing: true)
            }),
            ("A12 key missing", .keyMissing, { device in
                await device.launchAndClose()
                let id = try #require(device.pointer?.libraryId)
                _ = device.keychain.delete(device.item(id))
            }),
            ("A14 library missing with its key", .libraryMissing, { device in
                try device.writePointer(id, .created)
                _ = device.keychain.save(Data(repeating: 1, count: 32), as: device.item(id),
                                         replacing: false)
            }),
            ("B wrong key", .wrongKey, { device in
                await device.launchAndClose()
                let id = try #require(device.pointer?.libraryId)
                _ = device.keychain.save(Data(repeating: 7, count: 32), as: device.item(id),
                                         replacing: true)
            }),
        ]
        for (name, category, arrange) in cases {
            let device = VaultDevice()
            try await arrange(device)
            let pointerID = device.pointer?.libraryId ?? id
            let before = device.snapshot(pointerID)
            let (vault, outcome) = await device.launch()
            await vault.close()
            guard case let .failed(failure) = outcome else {
                Issue.record("\(name): not refused: \(outcome)")
                continue
            }
            #expect(failure.phase == .refused, "\(name)")
            if category == .wrongKey {
                #expect([.wrongKey, .wrongKeyOrDamaged].contains(failure.category), "\(name)")
            } else {
                #expect(failure.category == category, "\(name)")
            }
            #expect(device.snapshot(pointerID) == before, "\(name)")
        }
    }

    @Test func aSaveThatFindsAKeyIsKeyExists() async throws {
        let device = VaultDevice()
        device.keychain.failNextSave(with: .alreadyExists)
        let (vault, outcome) = await device.launch()
        guard case let .failed(failure) = outcome else {
            Issue.record("not refused: \(outcome)")
            return
        }
        #expect(failure == StartupFailure(phase: .creationFailed, category: .keyExists))
        await vault.close()

        let other = VaultDevice()
        other.keychain.failNextSave(with: .failed(-25_291))
        let (second, failed) = await other.launch()
        guard case let .failed(notSaved) = failed else {
            Issue.record("not refused: \(failed)")
            return
        }
        #expect(notSaved == StartupFailure(phase: .creationFailed, category: .keyNotSaved))
        await second.close()
        // The next launch continues the creation (A19).
        #expect(await other.launchAndClose() == [])
    }

    @Test func busyIsRetriedOnce() async throws {
        let device = VaultDevice()
        try FileManager.default.createDirectory(at: device.root.url,
                                                withIntermediateDirectories: true)
        let holder = LibraryLock(file: device.location.lock)
        #expect((try? holder.acquire(timeout: 0).get()) != nil)

        // Held throughout: Busy after the one retry.
        let start = Date()
        let (vault, outcome) = await device.launch()
        guard case let .failed(failure) = outcome else {
            Issue.record("not busy: \(outcome)")
            return
        }
        #expect(failure == StartupFailure(phase: .refused, category: .busy))
        // Two waits of 0.2 s and the retry's delay.
        #expect(Date().timeIntervalSince(start) >= 0.4)
        await vault.close()

        // Released during the retry's delay: the retry opens it.
        let retrying = device.vault(lockTimeout: 0.1, retry: .milliseconds(400))
        Task.detached {
            try? await Task.sleep(for: .milliseconds(200))
            holder.release()
        }
        guard case .opened = await retrying.open() else {
            Issue.record("the retry didn't open")
            return
        }
        await retrying.close()
    }

    @Test func failurePhases() async throws {
        // Refused: nothing changes.
        let refused = VaultDevice()
        try refused.writePointer(Data(repeating: 3, count: 16), .created)
        _ = refused.keychain.save(Data(repeating: 1, count: 32),
                                  as: refused.item(Data(repeating: 3, count: 16)), replacing: false)
        let before = refused.snapshot(Data(repeating: 3, count: 16))
        let (first, outcome) = await refused.launch()
        await first.close()
        guard case let .failed(failure) = outcome else {
            Issue.record("not refused")
            return
        }
        #expect(failure.phase == .refused)
        #expect(LibraryMessages.startup(failure).title == "kora didn't open your library")
        #expect(refused.snapshot(Data(repeating: 3, count: 16)) == before)

        // partialApplyFails: creation failed, NotProtected; the pointer and the
        // folder may exist, but no key was saved.
        let unprotected = VaultDevice()
        unprotected.protection.failApply()
        let (second, failed) = await unprotected.launch()
        await second.close()
        guard case let .failed(creation) = failed else {
            Issue.record("not failed")
            return
        }
        #expect(creation == StartupFailure(phase: .creationFailed, category: .notProtected))
        #expect(LibraryMessages.startup(creation).title
            == "kora couldn't finish making your library")
        let id = try #require(unprotected.pointer?.libraryId)
        #expect(unprotected.pointer?.kind == .creating)
        #expect(unprotected.key(id) == nil)
        #expect(unprotected.libraryFolders().count == 1)
    }

    @Test func protectionRunsWithoutAConnection() async throws {
        let device = VaultDevice()
        // Creating: protection is applied and read back before the key is
        // saved, so before Rust makes the library.
        let log = device.log
        // The first library is gone before reopening (spec 008 FR-008).
        do {
            let vault = device.vault(keychain: LoggingKeychain(device.keychain, log: log))
            guard case let .opened(library, _) = await vault.open() else {
                Issue.record("didn't open")
                return
            }
            let events = log.all
            let save = try #require(events.firstIndex(of: "keychain.save"))
            #expect(events[..<save].contains("protection.apply"))
            #expect(!events[save...].contains { $0.hasPrefix("protection") })
            // While the library is open, nothing calls protection.
            let calls = device.protection.calls.count
            _ = try library.addShow(address: "https://example.com/feed.xml", bytes: feed)
            await vault.dismissStartedAgain()
            #expect(device.protection.calls.count == calls)
            await vault.close()
        }

        // Opening: one read-only check, in the facts stage only.
        let opening = device.vault()
        let before = device.protection.calls.count
        guard case .opened = await opening.open() else {
            Issue.record("didn't reopen")
            return
        }
        #expect(Array(device.protection.calls[before...]) == ["check"])
        await opening.close()
    }
}
