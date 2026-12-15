#!/usr/bin/env dotnet
#:property Description="Hello World"
#:property Name=Value
#:package Some.Package@1.0
#:sdk Microsoft.NET.Sdk.Web
#:include "my helpers.cs"
#:unknown a b c

Console.WriteLine("#:property Description=Hello World");
#:property Late=Hello World
