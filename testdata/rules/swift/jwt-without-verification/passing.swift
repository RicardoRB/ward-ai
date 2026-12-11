import JWTKit

// signers.unverified(token, as: Payload.self) is only a comment here.
func readClaims(_ signers: JWTSigners, token: String) throws -> Payload {
  return try signers.verify(token, as: Payload.self)
}

func configure(_ signers: JWTSigners, secret: String) {
  signers.use(.hs256(key: secret))
  let note = "signers.use(.unsecured)"
  _ = note
}
