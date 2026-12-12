from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import modes


def build(key, nonce, tag):
    first = modes.GCM(nonce, tag, min_tag_length=4)
    second = AES.new(key, AES.MODE_GCM, nonce=nonce, mac_len=8)
    return first, second
