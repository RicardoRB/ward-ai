from pysnmp.hlapi import CommunityData
import pysnmp.hlapi as snmp


def auth():
    one = CommunityData("public", mpModel=0)
    two = snmp.CommunityData("public", mpModel=1)
    return one, two
