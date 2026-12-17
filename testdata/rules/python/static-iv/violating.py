from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes


def build(key):
    first = Cipher(algorithms.AES(key), modes.CBC(b"0000000000000000"))
    second = AES.new(key, AES.MODE_CBC, iv=b"0000000000000000")
    third = AES.new(key, AES.MODE_CBC, b"0000000000000000")
    fourth = Cipher(algorithms.AES(key), modes.CTR(b"0000000000000000"))
    return first, second, third, fourth
