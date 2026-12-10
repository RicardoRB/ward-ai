package example

val one = $$"cost: $$price and ${literal} and $plain"

val two = $$"""
    {"price": $$price, "name": $$${'$'}name}
    ${'$'}literal $plain
"""

val three = $$$"""a $$$value and $$other"""

val four = $$"""quote " inside "" here"""

val five = $$"""$$${items.map { it.toString() }}"""

val six = $$"ends with $$"
val seven = $$"""ends with $$"""
val eight = $$"lone $ and \n escape"
val nine = $$"${a}$${b}$$${c}"
val ten = $$$"""
    ${a} $$b $$$c $$${d { "x" }}
"""

fun call(): String = format($$"id $$id", $$"""x""")
