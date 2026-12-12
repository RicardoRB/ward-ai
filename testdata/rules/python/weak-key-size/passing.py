from cryptography.hazmat.primitives.asymmetric import ec, rsa
from Crypto.PublicKey import RSA


def build(size):
    first = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    second = rsa.generate_private_key(public_exponent=65537, key_size=size)
    third = RSA.generate(4096)
    fourth = ec.generate_private_key(ec.SECP256R1())
    return first, second, third, fourth


# rsa.generate_private_key(public_exponent=65537, key_size=1024)
_quoted = "RSA.generate(1024)"
