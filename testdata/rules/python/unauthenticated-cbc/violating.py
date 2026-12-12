import os

from Crypto.Cipher import AES
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes


def encrypt(key, iv, data):
    cipher = Cipher(algorithms.AES(key), modes.CBC(iv))
    return cipher.encryptor().update(data)


def legacy(key, iv):
    return AES.new(key, AES.MODE_CBC, iv)


def named(key, iv):
    return AES.new(key, mode=AES.MODE_CBC, iv=iv)
