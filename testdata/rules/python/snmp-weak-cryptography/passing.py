from pysnmp.hlapi import UsmUserData


def auth():
    one = UsmUserData("user", "authkey", "privkey")
    two = UsmUserData("user", authKey="a", privKey="p")
    note = "UsmUserData('user')"
    # UsmUserData("user")
    return one, two, note
