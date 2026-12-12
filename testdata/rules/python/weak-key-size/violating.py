from cryptography.hazmat.primitives.asymmetric import dsa, ec, rsa
from Crypto.PublicKey import RSA


def build():
    first = rsa.generate_private_key(public_exponent=65537, key_size=1024)
    second = dsa.generate_private_key(key_size=512)
    third = RSA.generate(1024)
    fourth = ec.generate_private_key(ec.SECP192R1())
    return first, second, third, fourth
