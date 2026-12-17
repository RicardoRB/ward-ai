from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import algorithms


def build(key, nonce):
    first = AES.new(key, AES.MODE_GCM, nonce=nonce)
    second = algorithms.AES(key)
    return first, second


# algorithms.ARC4(key)
_quoted = "algorithms.TripleDES(key)"
