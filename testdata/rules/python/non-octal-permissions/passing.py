os.chmod(path, 0o755)
os.chmod(path, mode)
os.mkdir(path)
os.umask(0o077)
os.chmod(path, 4096)

# os.chmod(path, 755)
_quoted = 'os.chmod(path, 755)'
