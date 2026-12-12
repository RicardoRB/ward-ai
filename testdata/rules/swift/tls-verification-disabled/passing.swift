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
