import os, random, sys
random.seed(1)
root = sys.argv[1]
def w(p, t):
    p = os.path.join(root, p); os.makedirs(os.path.dirname(p), exist_ok=True); open(p, 'w').write(t)
def cfg(d, lang):
    w(d+'/ward.toml', 'version = 2\n\n[checks.ward]\nenabled = true\nuses = "ward"\nprofiles = ["default"]\nrules-file = "ward-rules.toml"\n')
    w(d+'/ward-rules.toml', f'version = 1\n\n[select]\npreset = "strict"\nlanguages = ["{lang}"]\n')
cfg('py', 'python'); cfg('cs', 'csharp')
N, P = 3000, 60
names = []  # (module, class, kind)
for i in range(N):
    pkg = f'pkg{i % P}'
    lines = ['"""Module."""', 'from typing import NoReturn' if i % 10 == 0 else 'import os']
    bases = random.sample(names, min(3, len(names)))
    for m, c, _ in bases:
        lines.append(f'from {m} import {c}')
    lines.append('')
    kind = 'Error' if i % 3 == 0 else ('Enum' if i % 7 == 0 else 'Model')
    cls = f'C{i}{kind}'
    parent = next((c for _, c, k in bases if k == kind), {'Error': 'Exception', 'Enum': 'Enum', 'Model': 'object'}[kind])
    if kind == 'Enum' and parent == 'Enum':
        lines.append('from enum import Enum')
    lines += [f'class {cls}({parent}):', '    """A class."""', '']
    if kind == 'Enum':
        lines += ['    A = 1', '    B = 2']
    else:
        for k in range(8):
            lines += [f'    def method{k}(self, value):', '        """Do it."""', f'        self.field{k} = value', f'        return value + {k}', '']
    if i % 10 == 0:
        lines += [f'def fail{i}(message) -> NoReturn:', '    """Fail."""', '    raise ValueError(message)']
    w(f'py/{pkg}/m{i}.py', '\n'.join(lines) + '\n')
    names.append((f'{pkg}.m{i}', cls, kind))
for p in range(P):
    w(f'py/pkg{p}/__init__.py', ''.join(f'from .m{i} import {names[i][1]}\n' for i in range(p, N, P)))
big = ['"""Big."""', 'class Big:', '    """Big."""', '']
for k in range(1000):
    big += [f'    def method{k}(self, value):', '        """Do it."""', f'        self.field{k} = value', f'        return value + {k}', '']
w('py/big.py', '\n'.join(big) + '\n')
for i in range(2000):
    base = f' : C{random.randrange(i)}' if i and i % 2 else ''
    body = ''.join(f'    public int Field{k};\n    public int Method{k}(int value)\n    {{\n        var total = value + Field{k};\n        return total + new C{random.randrange(i+1)}().Method0(total);\n    }}\n' for k in range(8))
    w(f'cs/src/N{i % 40}/C{i}.cs', f'using System;\nusing System.Collections.Generic;\n\nnamespace App.N{i % 40}\n{{\npublic class C{i}{base}\n{{\n{body}}}\n}}\n'.replace('new C', 'new App.N0.C') if False else f'using System;\n\nnamespace App\n{{\npublic class C{i}{base}\n{{\n{body}}}\n}}\n')
w('cs/App.csproj', '<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup></Project>\n')
