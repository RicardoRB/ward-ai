import paramiko


def run(client, name):
    client.exec_command("ls " + name)
    client.exec_command(f"cat {name}")
    client.exec_command(name, timeout=3)
