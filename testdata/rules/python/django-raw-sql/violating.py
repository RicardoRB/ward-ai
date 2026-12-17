from django.db.models.expressions import RawSQL
from django.db.models import expressions


def find(name):
    one = Entry.objects.raw("select * from entry where name = '%s'" % name)
    two = RawSQL("select 1", [])
    three = expressions.RawSQL("select 2", [])
    return one, two, three
