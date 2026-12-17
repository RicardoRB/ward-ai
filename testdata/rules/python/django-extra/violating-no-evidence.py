def find(name):
    return Entry.objects.extra(where=[name])
