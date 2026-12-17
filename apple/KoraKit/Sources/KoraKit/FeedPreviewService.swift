import Foundation

/// Retrieves a feed for a preview (contracts/feed-preview.md): `https` only,
/// bounded in size, time and redirects, and storing nothing.
public final class FeedPreviewService: FeedTransport {
    public static let defaultMaxBytes = 25 * 1024 * 1024
    static let maxRedirects = 5
    private static let accept =
        "application/rss+xml, application/atom+xml, application/xml, text/xml, */*"

    private let session: URLSession
    private let maxBytes: Int

    var configuration: URLSessionConfiguration { session.configuration }

    public convenience init() {
        self.init(configuration: .ephemeral)
    }

    init(configuration base: URLSessionConfiguration, maxBytes: Int = defaultMaxBytes) {
        let configuration = base.copy() as! URLSessionConfiguration
        configuration.urlCache = nil
        configuration.httpCookieStorage = nil
        configuration.urlCredentialStorage = nil
        configuration.httpShouldSetCookies = false
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.waitsForConnectivity = false
        configuration.timeoutIntervalForRequest = 30
        configuration.timeoutIntervalForResource = 60
        session = URLSession(configuration: configuration, delegate: NoAutomaticRedirects(),
                             delegateQueue: nil)
        self.maxBytes = maxBytes
    }

    deinit {
        session.invalidateAndCancel()
    }

    public func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure> {
        var url = request.url
        for hop in 0...Self.maxRedirects {
            var urlRequest = URLRequest(url: url)
            urlRequest.setValue(Self.accept, forHTTPHeaderField: "Accept")
            urlRequest.httpShouldHandleCookies = false
            let bytes: URLSession.AsyncBytes
            let response: URLResponse
            do {
                (bytes, response) = try await session.bytes(for: urlRequest)
            } catch {
                return .failure(Self.failure(for: error))
            }
            guard let http = response as? HTTPURLResponse else {
                bytes.task.cancel()
                return .failure(.internalFault)
            }
            if (300...399).contains(http.statusCode),
               let location = http.value(forHTTPHeaderField: "Location") {
                bytes.task.cancel()
                // Follow redirects here, not in URLSession, so every hop is
                // checked: at most five, and each must stay on https.
                guard hop < Self.maxRedirects,
                      let next = URL(string: location, relativeTo: url)?.absoluteURL,
                      next.scheme?.lowercased() == "https"
                else {
                    return .failure(.cannotReachServer)
                }
                url = next
                continue
            }
            guard (200...299).contains(http.statusCode) else {
                bytes.task.cancel()
                return .failure(.serverError(http.statusCode))
            }
            if http.expectedContentLength > Int64(maxBytes) {
                bytes.task.cancel()
                return .failure(.tooLarge)
            }
            var data = Data()
            data.reserveCapacity(Int(min(max(http.expectedContentLength, 0), Int64(maxBytes))))
            do {
                for try await byte in bytes {
                    data.append(byte)
                    if data.count > maxBytes {
                        bytes.task.cancel()
                        return .failure(.tooLarge)
                    }
                }
            } catch {
                return .failure(Self.failure(for: error))
            }
            return .success(data)
        }
        return .failure(.cannotReachServer)
    }

    /// The contract's failure table; never includes system error text.
    static func failure(for error: any Error) -> PreviewFailure {
        guard let error = error as? URLError else { return .internalFault }
        switch error.code {
        case .notConnectedToInternet, .networkConnectionLost, .dataNotAllowed,
             .internationalRoamingOff:
            return .offline
        case .timedOut:
            return .timedOut
        case .cannotFindHost, .cannotConnectToHost, .dnsLookupFailed, .secureConnectionFailed,
             .serverCertificateUntrusted, .serverCertificateHasBadDate,
             .serverCertificateHasUnknownRoot, .serverCertificateNotYetValid,
             .clientCertificateRejected, .clientCertificateRequired,
             .appTransportSecurityRequiresSecureConnection, .httpTooManyRedirects,
             .redirectToNonExistentLocation, .badServerResponse, .userAuthenticationRequired,
             .userCancelledAuthentication:
            return .cannotReachServer
        default:
            return .internalFault
        }
    }
}

/// Hands every redirect back to `FeedPreviewService.fetch` to check. Stateless.
private final class NoAutomaticRedirects: NSObject, URLSessionTaskDelegate, Sendable {
    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest) async -> URLRequest? {
        nil
    }
}
