import JWTKit

func readClaims(_ keys: JWTKeyCollection, token: String) async throws -> Payload {
  return try await keys.unverified(token, as: Payload.self)
}

func configure(_ keys: JWTKeyCollection) async {
  await keys.addUnsecuredNone()
}

let signer = JWTSigner.unsecuredNone
