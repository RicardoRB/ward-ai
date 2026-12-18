from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes


def read_with_cryptography(key, nonce, tag, data):
    decryptor = Cipher(algorithms.AES(key), modes.GCM(nonce, tag)).decryptor()
    plain = decryptor.update(data)
    return plain + decryptor.finalize()


def read_with_pycryptodome(key, nonce, tag, data):
    cipher = AES.new(key, AES.MODE_GCM, nonce=nonce)
    plain = cipher.decrypt(data)
    cipher.verify(tag)
    return plain


def one_step(key, nonce, tag, data):
    cipher = AES.new(key, AES.MODE_GCM, nonce=nonce)
    return cipher.decrypt_and_verify(data, tag)


def not_authenticated(key, iv, data):
    cipher = AES.new(key, AES.MODE_CBC, iv)
    return cipher.decrypt(data)


def handed_back(key, nonce, tag):
    return Cipher(algorithms.AES(key), modes.GCM(nonce, tag)).decryptor()
