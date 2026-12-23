import Foundation
import KoraTrustLabKit
import Observation

/// Experiment results. Lines never contain a sentinel, title, address or key:
/// only outcomes, counts, states and timings.
@MainActor @Observable
final class LabLog {
    enum Outcome: String {
        case pass = "Pass"
        case fail = "Fail"
        case info = "Info"
        case blocked = "Blocked"

        var symbol: String {
            switch self {
            case .pass: "checkmark.circle"
            case .fail: "xmark.octagon"
            case .info: "info.circle"
            case .blocked: "pause.circle"
            }
        }
    }

    struct Line: Identifiable {
        let id = UUID()
        let date = Date()
        let experiment: String
        let outcome: Outcome
        let detail: String
    }

    private(set) var lines: [Line] = []

    func add(_ experiment: String, _ outcome: Outcome, _ detail: String) {
        lines.append(Line(experiment: experiment, outcome: outcome, detail: detail))
    }

    func clear() {
        lines.removeAll()
    }

    /// A plain-text report for the plan's Verification table.
    var report: String {
        let device = ProcessInfo.processInfo.operatingSystemVersionString
        var text = "kora trust lab results (spec 003)\n\(device)\n\n"
        for line in lines {
            text += "\(line.date.ISO8601Format())\t\(line.experiment)\t\(line.outcome.rawValue)\t\(line.detail)\n"
        }
        return text
    }
}

/// Where the lab keeps its files: its own subdirectory of Application
/// Support, so a reset removes only lab data.
enum LabPaths {
    static var root: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent("TrustLab", isDirectory: true)
    }

    static func directory(_ name: String) throws -> URL {
        let url = root.appendingPathComponent(name, isDirectory: true)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }

    /// The app's whole container (sandbox home), for the sentinel scan.
    static var container: URL {
        URL(fileURLWithPath: NSHomeDirectory(), isDirectory: true)
    }

    static func sentinels() throws -> [String] {
        guard let url = Bundle.main.url(forResource: "sentinels", withExtension: "txt") else {
            throw CocoaError(.fileNoSuchFile)
        }
        return try parseSentinels(text: String(contentsOf: url, encoding: .utf8))
    }

    static func reset() throws {
        if FileManager.default.fileExists(atPath: root.path) {
            try FileManager.default.removeItem(at: root)
        }
    }
}

/// The lab's Keychain items (contracts/key-lifecycle.md "Storage").
enum LabKeys {
    static let vault = KeychainStore(service: "com.kafkade.kora.trustlab.vault")
    static let root = KeychainStore(service: "com.kafkade.kora.trustlab.root")
    static let dlkAccount = "dlk.v1"

    static func rootAccount(_ version: UInt32) -> String {
        "rk.\(version)"
    }
}

/// A short, non-secret description of an error for the results.
func describe(_ error: Error) -> String {
    if let error = error as? LabError { return "LabError.\(error)" }
    if let error = error as? KeychainError { return "KeychainError.\(error)" }
    let error = error as NSError
    return "\(error.domain) \(error.code)"
}
