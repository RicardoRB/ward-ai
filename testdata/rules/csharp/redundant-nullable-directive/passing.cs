using System;

class Text
{
    const string Sample = @"
#nullable enable
#nullable enable
";
}

#nullable disable
class Names
{
    string first;
#nullable restore
    string second;
#nullable disable
    string fifth;
#nullable enable
    string sixth;
#nullable enable annotations
    string? third;
}
