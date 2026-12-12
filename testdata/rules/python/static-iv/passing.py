import os

from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes


def build(key):
    iv = os.urandom(16)
    first = Cipher(algorithms.AES(key), modes.CBC(iv))
    second = AES.new(key, AES.MODE_CBC, iv=iv)
    third = AES.new(key, AES.MODE_CBC)
    fourth = AES.new(key, AES.MODE_GCM, nonce=os.urandom(12))
    return first, second, third, fourth


# modes.CBC(b"0000000000000000")
NOTE = 'modes.CBC(b"0000000000000000")'
