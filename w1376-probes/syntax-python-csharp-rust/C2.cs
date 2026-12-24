using System.Linq;
class C2
{
    static object Read(int[] left, int[] right) =>
        (from _ in left
         join _f in right on _ equals _f
         select _f).ToList();
}
