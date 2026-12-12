import requests
import urllib.request

a = requests.get("http://example.org/data")
b = urllib.request.urlopen("http://example.org/feed")
requests.post("http://api.example.org/items", json={})
