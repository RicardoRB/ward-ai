from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import modes


def build(key, nonce, tag, size):
    first = modes.GCM(nonce, tag, min_tag_length=16)
    second = AES.new(key, AES.MODE_GCM, nonce=nonce, mac_len=12)
    third = AES.new(key, AES.MODE_GCM, nonce=nonce, mac_len=size)
    fourth = modes.GCM(nonce, tag)
    return first, second, third, fourth


# modes.GCM(nonce, tag, min_tag_length=4)
NOTE = "modes.GCM(nonce, tag, min_tag_length=4)"
