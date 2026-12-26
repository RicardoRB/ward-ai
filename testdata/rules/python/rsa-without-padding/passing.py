import rsa
from M2Crypto import RSA

key = RSA.load_pub_key("public.pem")
sealed = key.public_encrypt(data, RSA.pkcs1_oaep_padding)
packed = rsa.encrypt(message, public)
