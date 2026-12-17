from Crypto.Cipher import ARC4, DES3
from cryptography.hazmat.primitives.ciphers import algorithms


def build(key):
    first = DES3.new(key)
    second = ARC4.new(key)
    third = algorithms.TripleDES(key)
    fourth = algorithms.ARC4(key)
    return first, second, third, fourth
