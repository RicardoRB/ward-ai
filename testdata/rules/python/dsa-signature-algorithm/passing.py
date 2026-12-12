from Crypto.PublicKey import DSA
from cryptography.hazmat.primitives.asymmetric import dsa, ec, ed25519


def make():
    first = ed25519.Ed25519PrivateKey.generate()
    second = ec.generate_private_key(ec.SECP256R1())
    # the key size is below 2048, the weak-key-size rule reports these two
    third = dsa.generate_private_key(key_size=1024)
    fourth = DSA.generate(1024)
    return first, second, third, fourth


# dsa.generate_private_key(key_size=2048)
NOTE = "dsa.generate_private_key(key_size=2048)"
