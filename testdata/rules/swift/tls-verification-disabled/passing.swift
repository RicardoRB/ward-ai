final class Delegate: NSObject, URLSessionDelegate {
    func urlSession(_ session: URLSession, didReceive challenge: URLAuthenticationChallenge, completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        guard let trust = challenge.protectionSpace.serverTrust, SecTrustEvaluateWithError(trust, nil) else {
            completionHandler(.cancelAuthenticationChallenge, nil)
            return
        }
        completionHandler(.useCredential, URLCredential(trust: trust))
    }
}
let manager = ServerTrustManager(evaluators: ["x": PinnedCertificatesTrustEvaluator()])
// let c = URLCredential(trust: trust)
let note = "URLCredential(trust: trust) DisabledTrustEvaluator()"

func checkedByEvaluator(trust: SecTrust, evaluator: ServerTrustEvaluating) throws -> URLCredential {
    try evaluator.evaluate(trust, forHost: "example.test")
    return URLCredential(trust: trust)
}

final class Pinning: NSObject, URLSessionDelegate {
    static let pinned = Data()

    func urlSession(_ session: URLSession, didReceive challenge: URLAuthenticationChallenge, completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        guard let trust = challenge.protectionSpace.serverTrust,
              let leaf = SecTrustGetCertificateAtIndex(trust, 0),
              SecCertificateCopyData(leaf) as Data == Self.pinned else {
            completionHandler(.cancelAuthenticationChallenge, nil)
            return
        }
        completionHandler(.useCredential, URLCredential(trust: trust))
    }

    func answer(_ challenge: URLAuthenticationChallenge, done: (URLCredential?) -> Void) {
        let trust = challenge.protectionSpace.serverTrust!
        guard isTrusted(trust) else {
            done(nil)
            return
        }
        done(URLCredential(trust: trust))
    }

    func again(_ trust: SecTrust, done: (URLCredential?) -> Void) {
        if self.holds(chain: trust) {
            done(URLCredential(trust: trust))
        }
    }

    private func isTrusted(_ trust: SecTrust) -> Bool {
        return SecTrustEvaluateWithError(trust, nil)
    }

    private func holds(chain: SecTrust) -> Bool {
        var error: CFError?
        guard SecTrustEvaluateWithError(chain, &error) else { return false }
        return true
    }
}
