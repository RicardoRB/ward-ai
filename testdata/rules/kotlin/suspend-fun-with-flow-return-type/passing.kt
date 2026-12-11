package fixture

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf

fun numbers(): Flow<Int> = flowOf(1, 2)

suspend fun labels(): List<Flow<Int>> = emptyList()

suspend fun total(source: Flow<Int>): Int = 0

suspend fun Flow<Int>.sum(): Int = 0

suspend fun <T> first(source: Flow<T>, other: Flow<T>): T? = null

suspend fun lambdas(block: () -> Flow<Int>): Int = 0
// suspend fun numbers(): Flow<Int> = flowOf(1, 2)
val ward1032_0 = "suspend fun numbers(): Flow<Int> = flowOf(1, 2)"
