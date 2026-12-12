items = []
if items:
    pass


def read(request, label: str | None):
    value = request.POST.get("name")
    if value == "":
        return None
    if label == "":
        return None
    return value


def update(spec):
    if spec.channels is None:
        return None
    elif spec.channels == "":
        return []
    return spec.channels


def test_values(client):
    response = client.fetch()
    assert response["errors"] == []
    assert client.settings == {}
    assert response.name == ""
    assert response.rows() != []


def quoted(client):
    # items == []
    text = "items == [] and rows != {}"
    items = client.fetch()
    return text, items
