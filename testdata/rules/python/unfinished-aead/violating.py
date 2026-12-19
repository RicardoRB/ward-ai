from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes


def read_with_cryptography(key, nonce, tag, data):
    decryptor = Cipher(algorithms.AES(key), modes.GCM(nonce, tag)).decryptor()
    return decryptor.update(data)


def read_with_pycryptodome(key, nonce, data):
    cipher = AES.new(key, AES.MODE_GCM, nonce=nonce)
    return cipher.decrypt(data)
