import tarfile

first = tarfile.open("a.tar")
second = tarfile.open("a.tar", ignore_zeros=False)
third = tarfile.open("a.tar", mode="r:gz")
note = 'tarfile.open("a.tar", ignore_zeros=True)'
# tarfile.open("a.tar", ignore_zeros=True)
