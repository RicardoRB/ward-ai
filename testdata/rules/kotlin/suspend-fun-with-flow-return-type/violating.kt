package fixture

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf

suspend fun numbers(): Flow<Int> = flowOf(1, 2)

suspend fun labels(): List<Flow<Int>> = emptyList()

suspend fun fromParam(source: Flow<Int>): Flow<Int> = source

public suspend fun Flow<Int>.same(): kotlinx.coroutines.flow.Flow<Int> = this
