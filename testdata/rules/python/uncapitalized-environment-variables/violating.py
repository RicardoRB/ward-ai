import os

home = os.environ["home"]
path = os.environ.get("my_path")
debug = os.getenv("Debug", "0")
other = os.environ.get("db_url", "none")
