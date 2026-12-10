result = a if b else c
fn = lambda x, y=1, *args, **kw: x + y
fn0 = lambda: None
total = a + b - c * d / e // f % g ** h @ i
bits = a & b | c ^ d << 1 >> 2
flags = not a and b or c
compare = 1 < x <= 10 != y == z >= 0 > -1
membership = a in b and c not in d and e is f and g is not h
unary = -a + +b - ~c
chain = obj.attr.method(1, *args, key=value, **extra)[0][1:2:3][::2][:, 1]
ellipsis = items[..., 0]
lst = [x * 2 for x in range(10) if x % 2 if x > 2]
nested = [(i, j) for i in a for j in b]
st = {x for x in data}
mp = {k: v for k, v in pairs.items()}
gen = (x for x in data)
agen = [x async for x in source]
literal_list = [1, 2, 3,]
literal_set = {1, 2}
literal_dict = {"a": 1, **other, "b": 2}
literal_tuple = 1, 2, 3
empty = (), [], {}
single = (1,)
star_list = [*a, *b]
starred_call = call(*a, *b, **c, **d)
words = "one" "two" 'three'
raw = r"\d+" "text"
byts = b"bytes" rb"raw"
number = 0x1F + 0o7 + 0b1 + 1_000 + 1.5e-3 + 2j
constants = True, False, None
async def awaiting():
    return (await thing)
conditional_call = f(a if b else c)
keyword = f(a=1, b=2)
walrus = [y := f(x), y ** 2]
paren = (a + b) * c
subscript_tuple = d[1, 2]
