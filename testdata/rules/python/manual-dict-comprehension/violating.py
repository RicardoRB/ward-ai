mapping = {}
for key, value in pairs:
    mapping[key] = value
for key in keys:
    if key:
        mapping[key] = 1
headers = {}
for key, value in spec.headers.items():
    headers[key] = value
