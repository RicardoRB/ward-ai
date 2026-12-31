final class Delegate: NSObject, URLSessionDelegate {
    func urlSession(_ session: URLSession, didReceive challenge: URLAuthenticationChallenge, completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        completionHandler(.useCredential, URLCredential(trust: challenge.protectionSpace.serverTrust!))
    }
}
let manager = ServerTrustManager(evaluators: ["x": DisabledTrustEvaluator()])

final class Careless: NSObject {
    static let pinned = Data()
    var stored = Data()

    func logged(_ trust: SecTrust, done: (URLCredential) -> Void) {
        if let leaf = SecTrustGetCertificateAtIndex(trust, 0) {
            log(SecCertificateCopyData(leaf) as Data == Self.pinned)
        }
        done(URLCredential(trust: trust))
    }

    func oneBranch(_ trust: SecTrust, flag: Bool, done: (URLCredential) -> Void) {
        if flag {
            guard isTrusted(trust) else { return }
        }
        done(URLCredential(trust: trust))
    }

    func otherTrust(_ trust: SecTrust, _ other: SecTrust, done: (URLCredential) -> Void) {
        guard isTrusted(other), let leaf = SecTrustGetCertificateAtIndex(other, 0),
              SecCertificateCopyData(leaf) as Data == Self.pinned else { return }
        done(URLCredential(trust: trust))
    }

    func rootPin(_ trust: SecTrust, done: (URLCredential) -> Void) {
        guard let root = SecTrustGetCertificateAtIndex(trust, 1),
              SecCertificateCopyData(root) as Data == Self.pinned else { return }
        done(URLCredential(trust: trust))
    }

    func selfPin(_ trust: SecTrust, done: (URLCredential) -> Void) {
        guard let leaf = SecTrustGetCertificateAtIndex(trust, 0),
              SecCertificateCopyData(leaf) as Data == stored else { return }
        done(URLCredential(trust: trust))
    }

    func weakHelper(_ trust: SecTrust, done: (URLCredential) -> Void) {
        guard looksFine(trust) else { return }
        done(URLCredential(trust: trust))
    }

    func ignored(_ trust: SecTrust, done: (URLCredential) -> Void) {
        _ = isTrusted(trust)
        if !isTrusted(trust) { done(URLCredential(trust: trust)) }
    }

    func isTrusted(_ trust: SecTrust) -> Bool {
        return SecTrustEvaluateWithError(trust, nil)
    }

    func looksFine(_ trust: SecTrust) -> Bool {
        if SecTrustEvaluateWithError(trust, nil) { return true }
        return true
    }
}

final class Shadowed {
    func closureTrust(trust: SecTrust, others: [SecTrust], done: (URLCredential) -> Void) {
        guard isTrusted(trust) else { return }
        others.forEach { trust in done(URLCredential(trust: trust)) }
    }

    func loopTrust(trust: SecTrust, others: [SecTrust], done: (URLCredential) -> Void) {
        guard isTrusted(trust) else { return }
        for trust in others { done(URLCredential(trust: trust)) }
    }

    func shadowedHelper(trust: SecTrust, done: (URLCredential) -> Void, isTrusted: (SecTrust) -> Bool) {
        guard isTrusted(trust) else { return }
        done(URLCredential(trust: trust))
    }

    private func isTrusted(_ trust: SecTrust) -> Bool {
        return SecTrustEvaluateWithError(trust, nil)
    }
}

final class Destructured {
    func declared(trust: SecTrust, other: (SecTrust, Int), done: (URLCredential) -> Void) {
        guard isTrusted(trust) else { return }
        do {
            let (trust, _) = other
            done(URLCredential(trust: trust))
        }
    }

    func assigned(_ first: SecTrust, other: (SecTrust, Int), done: (URLCredential) -> Void) {
        var trust = first
        var count = 0
        guard isTrusted(trust) else { return }
        (trust, count) = other
        done(URLCredential(trust: trust))
    }

    private func isTrusted(_ trust: SecTrust) -> Bool {
        return SecTrustEvaluateWithError(trust, nil)
    }
}

final class Retyped {
    func typed(trust: SecTrust, other: SecTrust, done: (URLCredential) -> Void) {
        guard isTrusted(trust) else { return }
        do {
            let trust: SecTrust = other
            done(URLCredential(trust: trust))
        }
        do {
            let n = 1, trust: SecTrust = other
            done(URLCredential(trust: trust))
        }
        if let trust: SecTrust = maybe {
            done(URLCredential(trust: trust))
        }
        while var trust: SecTrust = next() {
            done(URLCredential(trust: trust))
        }
    }

    private func isTrusted(_ trust: SecTrust) -> Bool {
        return SecTrustEvaluateWithError(trust, nil)
    }
}
