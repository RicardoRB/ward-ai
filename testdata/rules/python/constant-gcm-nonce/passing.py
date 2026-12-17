import os

from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
from cryptography.hazmat.primitives.ciphers.aead import AESGCM


def seal(key, data):
    nonce = os.urandom(12)
    first = AESGCM(key).encrypt(nonce, data, None)
    second = Cipher(algorithms.AES(key), modes.GCM(nonce))
    third = AES.new(key, AES.MODE_GCM, nonce=nonce)
    fourth = AES.new(key, AES.MODE_GCM)
    return first, second, third, fourth


# AESGCM(key).encrypt(b"123456789012", data, None)
NOTE = 'AESGCM(key).encrypt(b"123456789012", data, None)'
