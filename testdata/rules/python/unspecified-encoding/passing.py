open("data.txt", "w", encoding="utf-8")
open("data.bin", "rb")
open("data.bin", "wb")
open("data.bin", "r+b")
open("data.bin", mode="rb")
Path("data.txt").read_text(encoding="utf-8")
Path("data.bin").read_bytes()
Path("data.bin").open("rb")
# open("data.txt", "w")
_quoted = 'open("data.txt", "w")'
def open_it(path, mode="rb"):
    return Path(path).open(mode=mode)
