func policy(host: String) -> SecPolicy {
    return SecPolicyCreateSSL(true, host as CFString)
}
func server() -> SecPolicy {
    return SecPolicyCreateSSL(false, nil)
}
// let p = SecPolicyCreateSSL(true, nil)
let note = "SecPolicyCreateSSL(true, nil)"
