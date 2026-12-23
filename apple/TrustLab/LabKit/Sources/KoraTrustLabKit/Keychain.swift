import Foundation
import Security

/// Keychain accessibility values the trust lab compares (research R4, R7).
public enum KeychainAccessibility: String, CaseIterable, Sendable {
    case whenUnlockedThisDeviceOnly
    case afterFirstUnlockThisDeviceOnly
    case whenUnlocked
    case afterFirstUnlock

    var value: CFString {
        switch self {
        case .whenUnlockedThisDeviceOnly: kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        case .afterFirstUnlockThisDeviceOnly: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        case .whenUnlocked: kSecAttrAccessibleWhenUnlocked
        case .afterFirstUnlock: kSecAttrAccessibleAfterFirstUnlock
        }
    }

    /// Synchronizable items can't use a `ThisDeviceOnly` value.
    public var isDeviceOnly: Bool {
        self == .whenUnlockedThisDeviceOnly || self == .afterFirstUnlockThisDeviceOnly
    }

    static func named(_ value: String) -> KeychainAccessibility? {
        allCases.first { $0.value as String == value }
    }
}

/// An item's attributes, never its data.
public struct KeychainItem: Sendable, Equatable {
    public let account: String
    public let synchronizable: Bool
    public let accessibility: KeychainAccessibility?
}

public enum KeychainError: Error, Equatable {
    case status(OSStatus)
    /// A synchronizable item with a `ThisDeviceOnly` accessibility.
    case invalidCombination
}

/// Generic-password items for one service (contracts/key-lifecycle.md
/// "Storage"). Keys are generated in Rust and only stored here; nothing is
/// written to a file, and item data is never logged.
public struct KeychainStore: Sendable {
    public let service: String

    public init(service: String) {
        self.service = service
    }

    private func query(_ account: String?) -> [CFString: Any] {
        var query: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: service,
            kSecUseDataProtectionKeychain: true,
            kSecAttrSynchronizable: kSecAttrSynchronizableAny,
        ]
        if let account { query[kSecAttrAccount] = account }
        return query
    }

    /// Replaces any item for `account`, synchronized or not.
    public func store(
        _ data: Data, account: String, accessibility: KeychainAccessibility, synchronizable: Bool
    ) throws {
        if synchronizable && accessibility.isDeviceOnly { throw KeychainError.invalidCombination }
        try delete(account: account)
        var attributes = query(account)
        attributes[kSecAttrSynchronizable] = synchronizable
        attributes[kSecAttrAccessible] = accessibility.value
        attributes[kSecValueData] = data
        let status = SecItemAdd(attributes as CFDictionary, nil)
        guard status == errSecSuccess else { throw KeychainError.status(status) }
    }

    public func read(account: String) throws -> Data? {
        var request = query(account)
        request[kSecReturnData] = true
        request[kSecMatchLimit] = kSecMatchLimitOne
        var result: CFTypeRef?
        let status = SecItemCopyMatching(request as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess else { throw KeychainError.status(status) }
        return result as? Data
    }

    public func delete(account: String) throws {
        let status = SecItemDelete(query(account) as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else {
            throw KeychainError.status(status)
        }
    }

    public func deleteAll() throws {
        let status = SecItemDelete(query(nil) as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else {
            throw KeychainError.status(status)
        }
    }

    public func items() throws -> [KeychainItem] {
        var request = query(nil)
        request[kSecReturnAttributes] = true
        request[kSecMatchLimit] = kSecMatchLimitAll
        var result: CFTypeRef?
        let status = SecItemCopyMatching(request as CFDictionary, &result)
        if status == errSecItemNotFound { return [] }
        guard status == errSecSuccess, let found = result as? [[CFString: Any]] else {
            throw KeychainError.status(status)
        }
        return found.map { attributes in
            KeychainItem(
                account: attributes[kSecAttrAccount] as? String ?? "",
                synchronizable: (attributes[kSecAttrSynchronizable] as? Bool) ?? false,
                accessibility: (attributes[kSecAttrAccessible] as? String).flatMap(KeychainAccessibility.named)
            )
        }.sorted { $0.account < $1.account }
    }
}
