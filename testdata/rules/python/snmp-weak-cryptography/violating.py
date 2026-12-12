from pysnmp.hlapi import UsmUserData
import pysnmp.hlapi as snmp


def auth():
    one = UsmUserData("user")
    two = UsmUserData("user", "authkey")
    three = snmp.UsmUserData()
    return one, two, three
