from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import modes


def build(key, iv, nonce):
    first = AES.new(key, AES.MODE_GCM, nonce=nonce)
    second = modes.CBC(iv)
    return first, second


# modes.ECB()
_quoted = "AES.new(key, AES.MODE_ECB)"
