import AVFoundation
import Foundation
import KoraTrustLabKit
import SwiftUI
import UIKit

/// FR-009, SC-007, research R7: save progress every 10 seconds while playing
/// with the iPhone locked, at each data protection level, with the matching
/// Keychain accessibility. Records success, failure and delay per tick.
@MainActor @Observable
final class LockedPlayback {
    static let name = "Locked playback"

    enum Level: String, CaseIterable, Identifiable {
        case complete
        case completeUnlessOpen
        case completeUntilFirstUserAuthentication

        var id: String { rawValue }

        var protection: FileProtectionType {
            switch self {
            case .complete: .complete
            case .completeUnlessOpen: .completeUnlessOpen
            case .completeUntilFirstUserAuthentication: .completeUntilFirstUserAuthentication
            }
        }

        var accessibility: KeychainAccessibility {
            self == .completeUntilFirstUserAuthentication ? .afterFirstUnlockThisDeviceOnly : .whenUnlockedThisDeviceOnly
        }
    }

    struct Tick {
        let saved: Bool
        let delay: Duration
        let error: String?
    }

    var level = Level.completeUntilFirstUserAuthentication
    private(set) var running = false
    private(set) var ticks: [Tick] = []
    private(set) var events: [String] = []
    private var player: AVAudioPlayer?
    private var loop: Task<Void, Never>?
    private var vault: LabVault?
    private var observers: [NSObjectProtocol] = []

    func start(log: LabLog) {
        do {
            let directory = try LabPaths.directory("locked/\(level.rawValue)")
            try? FileManager.default.removeItem(at: directory)
            try FileManager.default.createDirectory(
                at: directory, withIntermediateDirectories: true,
                attributes: [.protectionKey: level.protection])
            let key = try generateKey()
            try LabKeys.vault.store(key, account: "dlk.locked.\(level.rawValue)", accessibility: level.accessibility, synchronizable: false)
            let path = directory.appendingPathComponent("vault.db")
            let vault = try LabVault.create(path: path.path, keyBytes: key)
            for name in try FileManager.default.contentsOfDirectory(atPath: directory.path) {
                try FileManager.default.setAttributes([.protectionKey: level.protection], ofItemAtPath: directory.appendingPathComponent(name).path)
            }
            self.vault = vault
            guard let clip = Bundle.main.url(forResource: "silence-60s", withExtension: "m4a") else {
                log.add(Self.name, .fail, "missing synthetic audio clip")
                return
            }
            try AVAudioSession.sharedInstance().setCategory(.playback)
            try AVAudioSession.sharedInstance().setActive(true)
            let player = try AVAudioPlayer(contentsOf: clip)
            player.numberOfLoops = -1
            player.play()
            self.player = player
            ticks = []
            events = []
            observe()
            running = true
            let start = ContinuousClock.now
            loop = Task { [weak self] in
                var n = 1
                while !Task.isCancelled {
                    let due = start.advanced(by: .seconds(10 * n))
                    try? await Task.sleep(until: due, clock: .continuous)
                    self?.tick(due: due)
                    n += 1
                }
            }
            log.add(Self.name, .info, "started at \(level.rawValue) with \(level.accessibility.rawValue); lock the iPhone for 5 minutes")
        } catch {
            log.add(Self.name, .fail, "start: \(describe(error))")
        }
    }

    private func tick(due: ContinuousClock.Instant) {
        let delay = ContinuousClock.now - due
        do {
            try vault?.recordTick(atMs: Int64(Date().timeIntervalSince1970 * 1000))
            ticks.append(Tick(saved: true, delay: delay, error: nil))
        } catch {
            ticks.append(Tick(saved: false, delay: delay, error: describe(error)))
        }
    }

    private func observe() {
        let center = NotificationCenter.default
        for (name, text) in [
            (UIApplication.protectedDataWillBecomeUnavailableNotification, "protected data unavailable"),
            (UIApplication.protectedDataDidBecomeAvailableNotification, "protected data available"),
        ] {
            observers.append(center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.events.append("tick \(self?.ticks.count ?? 0): \(text)") }
            })
        }
    }

    func stop(log: LabLog) {
        loop?.cancel()
        player?.stop()
        try? vault?.close()
        vault = nil
        for observer in observers { NotificationCenter.default.removeObserver(observer) }
        observers = []
        running = false
        let saved = ticks.filter(\.saved).count
        let failed = ticks.count - saved
        let worst = ticks.map(\.delay).max() ?? .zero
        let errors = Set(ticks.compactMap(\.error)).sorted().joined(separator: ", ")
        log.add(Self.name, .info,
                "\(level.rawValue): ticks \(ticks.count), saved \(saved), failed \(failed), worst delay \(worst)\(errors.isEmpty ? "" : ", errors \(errors)"); events: \(events.joined(separator: "; "))")
    }
}

struct LockedPlaybackView: View {
    let log: LabLog
    @State private var model = LockedPlayback()

    var body: some View {
        StepList(
            title: LockedPlayback.name,
            note: "For each level: start, lock the iPhone for 5 minutes, unlock, stop. Run on a physical iPhone with a passcode; the simulator has no data protection."
        ) {
            Picker("Level", selection: $model.level) {
                ForEach(LockedPlayback.Level.allCases) { Text($0.rawValue).tag($0) }
            }
            .disabled(model.running)
            if model.running {
                Text("Ticks: \(model.ticks.count), saved \(model.ticks.filter(\.saved).count)")
                Button("Stop and record") { model.stop(log: log) }
            } else {
                Button("Start playback and ticks") { model.start(log: log) }
            }
        }
    }
}
