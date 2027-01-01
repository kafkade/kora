import Foundation
import KafkadeKeychain

/// The Keychain item that holds a library's database key (spec 006
/// data-model.md `Database key item`): `database.<library id>` in the vault
/// format's naming, device-only, readable after the first unlock, with no Face
/// ID, never synced. Every save uses `replacing: false`.
public enum LibraryItems {
    /// The apps' service.
    public static let service = "kora.library"
    #if DEBUG
    /// The Debug UI test fixture's service, apart from the apps' (Q6).
    public static let uiTestService = "kora.library.uitest"
    #endif
    /// The Info.plist key that names the access group.
    public static let accessGroupKey = "KoraKeychainAccessGroup"

    /// The build's Keychain access group; `nil` when the Info.plist key is
    /// missing or empty, which is `NoAccessGroup`.
    public static func accessGroup(in bundle: Bundle = .main) -> String? {
        guard let group = bundle.object(forInfoDictionaryKey: accessGroupKey) as? String,
              !group.isEmpty
        else { return nil }
        return group
    }

    /// The database key item for a 16-byte library id; `nil` for any other length.
    public static func databaseKey(library: Data, service: String = service,
                                   accessGroup: String) -> KeychainItem?
    {
        guard let id = LibraryID(bytes: library) else { return nil }
        return .databaseKey(library: id, service: service, accessGroup: accessGroup,
                            availability: .afterFirstUnlock, faceID: .notRequired)
    }
}
