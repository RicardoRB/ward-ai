import tarfile

first = tarfile.open("a.tar", ignore_zeros=True)
second = tarfile.TarFile("b.tar", "r", ignore_zeros=True)
