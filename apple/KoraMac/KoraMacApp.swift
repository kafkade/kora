import AppKit
import KoraKit
import SwiftUI

@main
struct KoraMacApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @State private var model = AppModel()

    init() {
        // Nothing from an earlier import or export stays behind (spec 004).
        TemporaryFiles.emptyOwnFolder()
    }

    var body: some Scene {
        // One main window with the standard app, Edit, Window and Help menus.
        Window("kora", id: "library") {
            StartupGate {
                NavigationSplitView {
                    LibrarySidebar()
                        .navigationSplitViewColumnWidth(min: 200, ideal: 240)
                } detail: {
                    if let show = model.selection {
                        ShowView(show: show)
                    } else {
                        Text(model.library.shows.isEmpty ? "Add a show to begin." : "Choose a show.")
                            .foregroundStyle(.secondary)
                    }
                }
                .toolbar {
                    ToolbarItemGroup(placement: .navigation) {
                        AddMenu()
                        Button("Refresh All", systemImage: "arrow.clockwise") {
                            model.library.refreshAll()
                        }
                        .help("Refresh every show")
                        .disabled(model.library.shows.isEmpty || model.library.isRefreshingAll)
                    }
                }
            }
            .frame(minWidth: 640, minHeight: 400)
            .libraryPresentations()
            .background(NotRestorable())
            .environment(model)
        }
        .commands {
            CommandGroup(replacing: .newItem) {
                Button("Add a Show…") { model.showingAddShow = true }
                    .keyboardShortcut("n")
                    .disabled(!model.library.isOpen)
                Button("Import Subscriptions…") { model.showingImport = true }
                    .keyboardShortcut("i", modifiers: [.command, .shift])
                    .disabled(!model.library.isOpen)
                Button("Export Subscriptions…") { model.showingExport = true }
                    .keyboardShortcut("e", modifiers: [.command, .shift])
                    .disabled(model.library.shows.isEmpty)
            }
            CommandGroup(after: .newItem) {
                Divider()
                Button("Refresh All") { model.library.refreshAll() }
                    .keyboardShortcut("r")
                    .disabled(model.library.shows.isEmpty || model.library.isRefreshingAll)
                Button("Refresh Show") {
                    if let show = model.selection { model.library.refresh(show) }
                }
                .keyboardShortcut("r", modifiers: [.command, .shift])
                .disabled(model.selection == nil)
                Button("Stop Refreshing") { model.library.stopRefreshing() }
                    .keyboardShortcut(".")
                    .disabled(model.library.refreshing.isEmpty)
                Divider()
                Button("Remove Show…") { model.confirmingRemoval = model.selection }
                    .keyboardShortcut(.delete)
                    .disabled(model.selection == nil)
            }
        }
    }
}

/// The window's title is a show's name, so neither kora nor the system keeps
/// window state for the next launch (D1, research R11).
final class AppDelegate: NSObject, NSApplicationDelegate {
    func application(_ app: NSApplication, shouldSaveSecureApplicationState coder: NSCoder) -> Bool {
        false
    }

    func application(_ app: NSApplication, shouldRestoreSecureApplicationState coder: NSCoder)
        -> Bool
    {
        false
    }
}

/// Opts the hosting window out of state restoration.
private struct NotRestorable: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView { WindowWatcher() }
    func updateNSView(_ view: NSView, context: Context) {}

    private final class WindowWatcher: NSView {
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            window?.isRestorable = false
        }
    }
}
