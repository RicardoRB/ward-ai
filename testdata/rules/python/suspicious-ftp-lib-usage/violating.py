import ftplib
from ftplib import FTP


def connect(host):
    one = ftplib.FTP(host)
    two = FTP(host)
    return one, two
