from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import modes


def build(key):
    first = AES.new(key, AES.MODE_ECB)
    second = AES.new(key, mode=AES.MODE_ECB)
    third = modes.ECB()
    return first, second, third
