def read(connection, socket):
    try:
        return connection.recv(10)
    except socket.timeout:
        return None
