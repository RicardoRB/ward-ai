from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
from cryptography.hazmat.primitives.ciphers.aead import AESGCM


def seal(key, data):
    first = AESGCM(key).encrypt(b"123456789012", data, None)
    second = Cipher(algorithms.AES(key), modes.GCM(b"123456789012"))
    third = AES.new(key, AES.MODE_GCM, nonce=b"123456789012")
    return first, second, third
