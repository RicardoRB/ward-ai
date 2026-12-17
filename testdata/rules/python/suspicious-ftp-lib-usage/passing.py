import ftplib


def connect(host):
    secure = ftplib.FTP_TLS(host)
    note = "ftplib.FTP(host)"
    # ftplib.FTP(host)
    return secure, note


def FTP(host):
    return host


def other(host):
    return FTP(host)
