from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes


def encrypt(key, nonce, data):
    cipher = Cipher(algorithms.AES(key), modes.GCM(nonce))
    return cipher.encryptor().update(data)


def legacy(key):
    return AES.new(key, AES.MODE_GCM)


# modes.CBC(iv)
_text = "AES.MODE_CBC"
