func policy() -> SecPolicy {
    return SecPolicyCreateSSL(true, nil)
}
