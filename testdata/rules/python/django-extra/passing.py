from django.db import models


def find(name, other):
    one = Entry.objects.extra(order_by=["name"])
    two = Entry.objects.filter(name=name)
    three = other.extra
    note = "Entry.objects.extra(where=[name])"
    # Entry.objects.extra(where=[name])
    return one, two, three, note
