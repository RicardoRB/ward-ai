value = object()
name = "name"
getattr(value, name)
getattr(value, "name", None)
# getattr(value, "name")
_quoted = 'getattr(value, "name")'
