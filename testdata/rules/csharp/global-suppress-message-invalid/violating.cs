using System.Diagnostics.CodeAnalysis;

[assembly: SuppressMessage("Category", "Id: Title", Scope = "property", Target = "~P:N.C.P")]
[assembly: System.Diagnostics.CodeAnalysis.SuppressMessage("Category", "Id: Title", Scope = "member", Target = "N.C.#F")]
[assembly: SuppressMessageAttribute("Category", "Id: Title", Scope = "MEMBER", Target = "N.C.#M(System.Int32)")]
[module: SuppressMessage("Category", "Id: Title", Scope = "field", Target = "~F:N.C.F")]

namespace N
{
    class C
    {
        public int F;
    }
}
