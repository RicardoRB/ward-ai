import os
import tarfile


def read():
    return open("/srv/files/report.txt")


def unpack(path):
    with tarfile.open(path) as tar:
        tar.extractall("/srv/files", filter="data")
# return open(os.path.join("/srv/files", request.args["name"]))
_quoted = 'return open(os.path.join("/srv/files", request.args["name"]))'
