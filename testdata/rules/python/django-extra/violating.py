from django.db import models


def find(name):
    one = Entry.objects.extra(where=["name = '%s'" % name])
    two = Entry.objects.filter(a=1).extra(select={"n": "1"}, params=[])
    return one, two
