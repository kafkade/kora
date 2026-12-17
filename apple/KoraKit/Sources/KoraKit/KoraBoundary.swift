import Foundation

/// A checked feed address to retrieve. The address may carry a credential, so
/// only KoraKit's transport can read it, and every textual or reflected form of
/// this value shows just whether it is private (data-model.md `FeedRequest`).
public struct FeedRequest: Sendable, CustomStringConvertible, CustomDebugStringConvertible,
    CustomReflectable
{
    let url: URL
    public let isPrivate: Bool

    public var description: String { "FeedRequest(private: \(isPrivate))" }
    public var debugDescription: String { description }
    public var customMirror: Mirror {
        Mirror(self, children: ["isPrivate": isPrivate], displayStyle: .struct)
    }
}

/// The apps' only way into the shared Rust core (contracts/kora-ffi.md). Every
/// call returns a result; nothing here can trap.
public enum KoraBoundary {
    public static func prepare(address: String) -> Result<FeedRequest, PreviewFailure> {
        do {
            let request = try preparePreview(address: address)
            guard let url = URL(string: request.url) else {
                return .failure(.invalidAddress(.malformed))
            }
            return .success(FeedRequest(url: url, isPrivate: request.isPrivate))
        } catch {
            return .failure(PreviewFailure(boundaryError: error))
        }
    }

    public static func readPreview(_ data: Data) -> Result<FeedPreview, PreviewFailure> {
        do {
            return .success(try readFeedPreview(bytes: data))
        } catch {
            return .failure(PreviewFailure(boundaryError: error))
        }
    }
}
