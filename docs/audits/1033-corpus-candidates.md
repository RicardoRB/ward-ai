# Issue #1033: candidate corpora

Candidates for new pinned corpora, one or two per language. Only GitHub API metadata was read; nothing was downloaded.
The archive size is not known yet: "repo size" is the API `size` in KB (it includes git history, so an archive is smaller). Each tag was checked to exist.
None of them is in `testdata/corpus/archives.txt`: that needs the sha-256 of a download, and a real scan to confirm precision (see #1215).
Rejected by license or size: AGPL (IceCubesApp), NOASSERTION (AutoMapper, MediatR, lodash, date-fns), archived (eShopOnWeb), over 50 MB (Guava, Django, Pydantic, aspnetcore, Serilog).

| Language | owner/repo | License | Tag | Archive URL | Repo size (KB) | Why representative |
|---|---|---|---|---|---|---|
| Java | jhy/jsoup | MIT | jsoup-1.24.1 | https://github.com/jhy/jsoup/archive/refs/tags/jsoup-1.24.1.tar.gz | 7753 | Widely used HTML parser: string-heavy, parser state machines, a different shape from the Spring corpora. |
| Java | spring-petclinic/spring-petclinic-microservices | Apache-2.0 | v4.2.0 | https://github.com/spring-petclinic/spring-petclinic-microservices/archive/refs/tags/v4.2.0.tar.gz | 8632 | Current Spring Boot microservices layout (controllers, clients, config); complements the monolith petclinic. |
| Kotlin | Kotlin/kotlinx.serialization | Apache-2.0 | v1.13.0 | https://github.com/Kotlin/kotlinx.serialization/archive/refs/tags/v1.13.0.tar.gz | 11847 | Idiomatic modern Kotlin library: inline classes, sealed hierarchies, multiplatform source sets. |
| Kotlin | square/moshi | Apache-2.0 | parent-1.15.0 (no GitHub release; tag from the tags API, confirm it is the newest) | https://github.com/square/moshi/archive/refs/tags/parent-1.15.0.tar.gz | 5684 | Reflection and codegen JSON library; Java interop plus Kotlin. |
| Swift | kean/Nuke | MIT | 14.0.0 | https://github.com/kean/Nuke/archive/refs/tags/14.0.0.tar.gz | 17909 | Modern concurrency-based image pipeline (async/await, actors, Sendable). |
| Swift | apple/swift-argument-parser | Apache-2.0 | 1.8.2 | https://github.com/apple/swift-argument-parser/archive/refs/tags/1.8.2.tar.gz | 4105 | Property-wrapper and macro-style API from Apple; small and heavily documented. |
| Python | pallets/flask | BSD-3-Clause | 3.1.3 | https://github.com/pallets/flask/archive/refs/tags/3.1.3.tar.gz | 12227 | Reference web framework: decorators, context locals, typed modern Python. |
| Python | encode/httpx | BSD-3-Clause | 0.29.0 | https://github.com/encode/httpx/archive/refs/tags/0.29.0.tar.gz | 9020 | Typed async/sync HTTP client: protocols, transports, generics. |
| TypeScript | honojs/hono | MIT | v5.0.1 | https://github.com/honojs/hono/archive/refs/tags/v5.0.1.tar.gz | 10659 | Modern TypeScript web framework: heavy generics, many runtime adapters. |
| TypeScript | colinhacks/zod | MIT | v4.6.7 | https://github.com/colinhacks/zod/archive/refs/tags/v4.6.7.tar.gz | 27306 | Schema library with complex type-level code; large TypeScript surface. |
| JavaScript | expressjs/express | MIT | v5.3.0 | https://github.com/expressjs/express/archive/refs/tags/v5.3.0.tar.gz | 10064 | Canonical Node server code in plain JavaScript: middleware, request handling, security-relevant sinks. |
| JavaScript | fastify/fastify | MIT | v5.12.8 | https://github.com/fastify/fastify/archive/refs/tags/v5.12.8.tar.gz | 11262 | Plain-JavaScript server with plugins, hooks and schemas; different style from Express. |
| Rust | sharkdp/fd | Apache-2.0 | v10.5.2 | https://github.com/sharkdp/fd/archive/refs/tags/v10.5.2.tar.gz | 2720 | Small, idiomatic CLI application on clap and ignore; filesystem and process use. |
| Rust | ajeetdsouza/zoxide | MIT | v0.11.0 | https://github.com/ajeetdsouza/zoxide/archive/refs/tags/v0.11.0.tar.gz | 5043 | CLI with shell integration, and a database file. |
| C# | ardalis/CleanArchitecture | MIT | v12.0.1 | https://github.com/ardalis/CleanArchitecture/archive/refs/tags/v12.0.1.tar.gz | 4024 | Modern ASP.NET Core application template: layers, MediatR-style use cases, EF Core. |
| C# | FluentValidation/FluentValidation | Apache-2.0 | 12.2.0 | https://github.com/FluentValidation/FluentValidation/archive/refs/tags/12.2.0.tar.gz | 20054 | Widely used library with generics, expression trees and fluent APIs. |
