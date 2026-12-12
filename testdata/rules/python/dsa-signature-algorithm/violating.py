from Crypto.PublicKey import DSA
from cryptography.hazmat.primitives.asymmetric import dsa


def make():
    first = dsa.generate_private_key(key_size=2048)
    second = dsa.generate_private_key(3072)
    third = DSA.generate(2048)
    return first, second, third
