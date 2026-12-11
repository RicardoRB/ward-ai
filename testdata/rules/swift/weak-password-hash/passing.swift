func derive(password: String, salt: [UInt8]) {
    var derived = [UInt8](repeating: 0, count: 32)
    CCKeyDerivationPBKDF(CCPBKDFAlgorithm(kCCPBKDF2), password, password.utf8.count, salt, salt.count, CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256), 600000, &derived, 32)
    CCKeyDerivationPBKDF(CCPBKDFAlgorithm(kCCPBKDF2), password, password.utf8.count, salt, salt.count, CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256), rounds, &derived, 32)
    // CCKeyDerivationPBKDF(a, p, 1, s, 1, prf, 1000, &derived, 32)
    let note = "CCKeyDerivationPBKDF(a, p, 1, s, 1, prf, 1000, &derived, 32)"
}
