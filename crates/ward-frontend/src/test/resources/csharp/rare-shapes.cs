using System;
using System.Collections.Generic;

namespace Rare
{
    public unsafe class Shapes
    {
        public object Casts(object o, int x)
        {
            var a = (Func<int>)(() => x);
            var b = (System.Int32)(x);
            var c = (global::System.Object)(o);
            var d = (List<int>)(o, x);
            bool e = (o is Dictionary<A, B> k);
            return (T)(x).ToString();
        }

        public int Keywords(int x)
        {
            int size = sizeof(int);
            int y = checked(x + 1);
            int z = unchecked(x * 2);
            int w = default;
            int v = default(int);
            Span<int> s = stackalloc int[3] { 1, 2, 3 };
            Span<int> t = stackalloc[] { 4, 5 };
            int* p = stackalloc int[2];
            TypedReference r = __makeref(x);
            Type q = __reftype(r);
            int n = __refvalue(r, int);
            Func<int, int> f = delegate (int i) { return i; };
            Action g = async delegate { await Task.Yield(); };
            int[] items = [1, .. s.ToArray(), 3];
            var anon = new { Name = "a", x, o.Length };
            var list = new List<int[]> { new[] { 1 }, { 2 } };
            var map = new Dictionary<int, int> { { 1, 2 }, { 3, 4 }, };
            var obj = new Shapes { [0] = 1, Field = 2 };
            return size + y + z + w + v + n;
        }

        public string Patterns(object o, int[] xs, (int, int) pair)
        {
            if (o is var (a, b)) { }
            if (o is (int m, _)) { }
            if (o is Point { X: > 0, Y.Z: < 3 } pt) { }
            if (o is Point(1, 2)) { }
            if (o is (> 1 and < 5) or not null) { }
            if (xs is [1, .., var last]) { }
            if (xs is [_, .. var rest] all) { }
            if (o is int and >= 0 or string { Length: 0 }) { }
            if (o is List<int>) { }
            if (o is System.String) { }
            if (o is not int[]) { }
            return o switch
            {
                int i when i > 0 => "positive",
                string { Length: var len } => len.ToString(),
                (1, 2) => "pair",
                [] => "empty",
                _ => "other",
            };
        }
    }
}
