import JWTKit

func readClaims(_ signers: JWTSigners, token: String) throws -> Payload {
  return try signers.unverified(token, as: Payload.self)
}

func configure(_ signers: JWTSigners) {
  signers.use(.unsecured)
}

let signer = JWTSigner.unsecured
