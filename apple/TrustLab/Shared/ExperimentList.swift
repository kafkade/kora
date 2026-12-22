import KoraTrustLabKit
import SwiftUI

/// The developer harness: a list of experiments and their results. System
/// components only; this is not product UI (contracts/trust-lab.md).
struct ExperimentList: View {
    @State private var log = LabLog()

    var body: some View {
        NavigationStack {
            List {
                Section("Vault (device)") {
                    NavigationLink("Sentinel session") { SentinelSessionView(log: log) }
                    NavigationLink("Key failure cases") { KeyFailuresView(log: log) }
                    #if os(iOS)
                    NavigationLink("Locked playback") { LockedPlaybackView(log: log) }
                    #endif
                    NavigationLink("cipher_memory_security cost") { MemorySecurityView(log: log) }
                }
                Section("Keys") {
                    NavigationLink("Keychain behaviour") { KeychainBehaviourView(log: log) }
                    NavigationLink("Sync walk-through") { LifecycleView(log: log) }
                }
                Section("iCloud records") {
                    NavigationLink("Record inspection") { RecordInspectionView(log: log) }
                    NavigationLink("Deletion matrix") { DeletionMatrixView(log: log) }
                }
                Section("Sharing") {
                    NavigationLink("Share cases") { ShareCasesView(log: log) }
                }
                Section("Network audit") {
                    NavigationLink("Full session") { FullSessionView(log: log) }
                }
                Section("Results") {
                    NavigationLink("Results (\(log.lines.count))") { ResultsView(log: log) }
                }
            }
            .navigationTitle("Trust lab")
        }
        .task {
            // `--simulate-crash` writes the sentinel session and quits
            // mid-transaction; `--full-session` runs the automated experiments
            // and writes the report to Documents/lab-report.txt. Neither needs
            // UI automation.
            if CommandLine.arguments.contains("--simulate-crash") {
                SentinelSession.write(log: log)
                SentinelSession.crash(log: log)
            }
            guard CommandLine.arguments.contains("--full-session") else { return }
            await FullSession.run(log: log)
            let documents = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
            try? FileManager.default.createDirectory(at: documents, withIntermediateDirectories: true)
            try? log.report.write(to: documents.appendingPathComponent("lab-report.txt"), atomically: true, encoding: .utf8)
        }
    }
}

struct ResultsView: View {
    let log: LabLog

    var body: some View {
        List(log.lines) { line in
            VStack(alignment: .leading, spacing: 2) {
                Label("\(line.experiment): \(line.outcome.rawValue)", systemImage: line.outcome.symbol)
                    .font(.headline)
                Text(line.detail).font(.callout).textSelection(.enabled)
            }
        }
        .toolbar {
            ShareLink(item: log.report, preview: SharePreview("Trust lab results"))
            Button("Clear", role: .destructive) { log.clear() }
        }
        .navigationTitle("Results")
    }
}

/// A list of steps, each a button that runs one part of an experiment.
struct StepList<Content: View>: View {
    let title: String
    let note: String
    @ViewBuilder let content: Content

    var body: some View {
        List {
            Section { Text(note).font(.callout) }
            content
        }
        .navigationTitle(title)
    }
}

/// Runs every automated experiment in sequence while a network monitor
/// records destinations (SC-010, FR-024). Expected: CloudKit only, and only
/// when iCloud is configured.
struct FullSessionView: View {
    let log: LabLog
    @State private var running = false

    var body: some View {
        StepList(
            title: "Full session",
            note: "Start a network monitor first (Little Snitch or nettop on the Mac; for iPhone, rvictl and a packet capture), then run. Record every destination in the Verification table."
        ) {
            Button(running ? "Running…" : "Run every automated experiment") {
                running = true
                Task {
                    await FullSession.run(log: log)
                    running = false
                }
            }
            .disabled(running)
        }
    }
}

@MainActor
enum FullSession {
    static func run(log: LabLog) async {
        log.add("Full session", .info, "started")
        SentinelSession.write(log: log)
        SentinelSession.check(log: log)
        KeyFailures.run(log: log)
        MemorySecurity.run(log: log)
        KeychainBehaviour.list(log: log)
        ShareCases.run(log: log)
        if let cloud = LabCloud.store() {
            await RecordInspection.run(cloud: cloud, log: log)
        } else {
            log.add("Full session", .blocked, "iCloud not configured; CloudKit steps skipped")
        }
        log.add("Full session", .info, "finished")
    }
}
