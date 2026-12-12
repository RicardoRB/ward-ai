from pysnmp.hlapi import CommunityData


def auth():
    one = CommunityData("public", mpModel=2)
    two = CommunityData("public")
    note = "CommunityData('public', mpModel=0)"
    # CommunityData("public", mpModel=0)
    return one, two, note
