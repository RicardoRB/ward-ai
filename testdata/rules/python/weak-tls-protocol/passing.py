import ssl

from OpenSSL import SSL


def build():
    first = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    first.minimum_version = ssl.TLSVersion.TLSv1_2
    second = SSL.Context(SSL.TLS_METHOD)
    return first, second


# ssl.PROTOCOL_TLSv1
_quoted = "ssl.PROTOCOL_SSLv3 ssl.wrap_socket(sock)"
