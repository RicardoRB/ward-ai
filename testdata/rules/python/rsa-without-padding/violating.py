import rsa
from M2Crypto import RSA

key = RSA.load_pub_key("public.pem")
sealed = key.public_encrypt(data, RSA.no_padding)
raw = rsa.core.encrypt_int(message, public.e, public.n)
