public partial class B { }
internal partial struct T { }
file partial class F { }
public partial class Outer
{
    private partial class Inner { }
    partial void OnChanged();
    // partial class C { }
    private string text = "partial class C { }";
}
