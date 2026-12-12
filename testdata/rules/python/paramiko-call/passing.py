import paramiko


def run(client, name):
    client.exec_command("uptime")
    client.exec_command("ls -l", timeout=3)
    client.invoke_shell()
    note = 'client.exec_command(name)'
    # client.exec_command(name)
    return note
