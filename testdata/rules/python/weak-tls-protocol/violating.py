import ssl

from OpenSSL import SSL


def build(sock):
    first = ssl.SSLContext(ssl.PROTOCOL_TLSv1)
    second = ssl.SSLContext(ssl.PROTOCOL_SSLv3)
    third = ssl.TLSVersion.TLSv1_1
    fourth = SSL.Context(SSL.TLSv1_METHOD)
    fifth = ssl.wrap_socket(sock)
    return first, second, third, fourth, fifth
