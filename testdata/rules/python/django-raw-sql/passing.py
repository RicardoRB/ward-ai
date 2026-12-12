from django.db.models.expressions import RawSQL


def find(name, cursor):
    one = Entry.objects.filter(name=name)
    two = cursor.raw("select 1")
    note = "Entry.objects.raw(sql)"
    # RawSQL("select 1", [])
    return one, two, note
