import requests
import urllib.request

a = requests.get("https://example.org/data")
b = urllib.request.urlopen("https://example.org/feed")
c = requests.get("http://localhost:8000/health")
d = requests.get("http://127.0.0.1/health")
e = requests.get(url)
# requests.get("http://example.org")
text = 'requests.get("http://example.org")'
