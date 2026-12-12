import paramiko


def connect(host):
    client = paramiko.SSHClient()
    client.load_system_host_keys()
    client.set_missing_host_key_policy(paramiko.RejectPolicy())
    note = "client.set_missing_host_key_policy(paramiko.AutoAddPolicy())"
    # client.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    return client, note
