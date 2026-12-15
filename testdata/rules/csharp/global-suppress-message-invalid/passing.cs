using System;
using System.Diagnostics.CodeAnalysis;

[assembly: SuppressMessage("Category", "Id: Title", Scope = "member", Target = "~F:N.C.F")]
[assembly: SuppressMessage("Category", "Id: Title", Scope = "Type", Target = "~T:N.C")]
[assembly: SuppressMessage("Category", "Id: Title", Scope = "namespaceanddescendants", Target = "~N:N")]
[assembly: SuppressMessage("Category", "Id: Title", Scope = "module")]
[assembly: SuppressMessage("Category", "Id: Title")]
[assembly: CLSCompliant(true)]
[assembly: Other("Category", "Id: Title", Scope = "property", Target = "N.C.#F")]

namespace N
{
    class C
    {
        [SuppressMessage("Category", "Id: Title", Scope = "property")]
        public int F;
    }
}
