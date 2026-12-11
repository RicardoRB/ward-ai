// The file imports no JWT library, so the same names are not a token check.
func readClaims(_ store: Store, token: String) throws -> Payload {
  return try store.unverified(token, as: Payload.self)
}

func configure(_ store: Store) {
  store.addUnsecuredNone()
}

let signer = Store.unsecuredNone

// keys.unverified(token, as: Payload.self) is only a comment here.
let note = "keys.addUnsecuredNone()"
