//! The names the check knows, from the ASP.NET Core documentation and the documentation of the
//! well-known packages.

/// Calls that serve a page or what renders one, whatever they are called on.
pub const PAGE_CALLS: &[&str] = &[
    "AddControllersWithViews", "AddMvc", "AddRazorPages", "AddRazorViewEngine", "AddViews", "MapRazorPages", "AddRazorComponents",
    "MapRazorComponents", "AddServerSideBlazor", "MapBlazorHub", "UseBlazorFrameworkFiles", "UseDirectoryBrowser",
    "UseSpa", "MapFallbackToFile", "MapFallbackToPage", "MapFallbackToAreaPage", "UseWelcomePage", "UseSwaggerUI",
    "UseSwaggerUi", "UseSwaggerUi3", "UseReDoc", "UseSwaggerGen", "MapScalarApiReference", "MapSwaggerUI", "UseHangfireDashboard",
    "MapHangfireDashboard", "UseHealthChecksUI", "MapHealthChecksUI", "UseGraphQLPlayground", "UseGraphQLAltair",
    "UseGraphQLGraphiQL", "UseGraphQLVoyager", "UseGraphQLUI",
];

/// Controller and page helpers that render a view; only a call with no receiver is one.
pub const VIEW_HELPERS: &[&str] = &["View", "PartialView", "ViewComponent"];

/// The page calls that show nothing but the views of controllers. A partial view or a view component
/// given as a result is none: it is no `ViewResult`.
pub const OF_VIEWS: &[&str] = &["AddControllersWithViews", "AddMvc", "AddViews", "AddRazorViewEngine", "View"];

/// Calls on an application object that no list knows and that add no page of the project: what a
/// guard covers is the pages the project writes. `IdentityServer` answers with its own documents,
/// which other sites are meant to frame or which send their user on.
pub const NO_PROJECT_PAGE_CALLS: &[&str] = &["UseIdentityServer"];

/// Calls that send files, which show a page only when the project has one.
pub const STATIC_CALLS: &[&str] = &["UseStaticFiles", "UseFileServer", "MapStaticAssets", "UseDefaultFiles", "UseSpaStaticFiles"];

/// Base classes of a page or a component.
pub const PAGE_BASES: &[&str] = &["PageModel", "ComponentBase", "LayoutComponentBase", "RazorPage"];

/// Types that render components to HTML.
pub const PAGE_TYPES: &[&str] = &["HtmlRenderer", "RazorComponentResult"];

/// Calls on an application object that serve no page of their own. What they are given, such as a
/// handler or a middleware type, is judged where it is written.
pub const PLAIN_CALLS: &[&str] = &[
    // middleware
    "UseRouting", "UseEndpoints", "UseAuthentication", "UseAuthorization", "UseHttpsRedirection", "UseHsts", "UseCors",
    "UseExceptionHandler", "UseDefaultExceptionHandler", "UseStatusCodePages", "UseResponseCompression", "UseResponseCaching",
    "UseOutputCache", "UseRateLimiter", "UseWebSockets", "UseSession", "UseCookiePolicy", "UseForwardedHeaders",
    "UseRequestLocalization", "UseHttpLogging", "UseW3CLogging", "UseSerilogRequestLogging", "UseMiddleware", "UseAntiforgery",
    "UsePathBase", "UseRewriter", "UseHttpMethodOverride", "UseHeaderPropagation", "UseCertificateForwarding",
    "UseRequestDecompression", "UseRequestTimeouts", "UseHostFiltering", "Use", "Run", "Map", "MapWhen", "UseWhen",
    // endpoints
    "MapGet", "MapPost", "MapPut", "MapDelete", "MapPatch", "MapMethods", "MapGroup", "MapGrpcService",
    "MapGrpcReflectionService", "MapHealthChecks", "UseHealthChecks", "MapHub", "MapControllers", "MapControllerRoute",
    "MapDefaultControllerRoute", "MapAreaControllerRoute", "MapIdentityApi", "MapOpenApi", "UseOpenApi", "UseSwagger",
    "MapSwagger", "UseFastEndpoints", "MapFastEndpoints", "NewVersionedApi", "MapPrometheusScrapingEndpoint",
    "UseOpenTelemetryPrometheusScrapingEndpoint", "DescribeApiVersions", "UseStartup",
    // conventions of an endpoint
    "HasApiVersion", "MapToApiVersion", "IsApiVersionNeutral", "WithApiVersionSet", "ReportApiVersions", "WithDocumentPerVersion",
    "WithTags", "WithName", "WithSummary", "WithDescription", "WithGroupName", "WithMetadata", "WithOpenApi", "WithOrder",
    "WithRequestTimeout", "WithHttpLogging", "WithParameterValidation", "Produces", "ProducesProblem", "ProducesValidationProblem",
    "Accepts", "AllowAnonymous", "RequireAuthorization", "RequireCors", "RequireHost", "RequireRateLimiting", "DisableRateLimiting",
    "DisableRequestTimeout", "DisableAntiforgery", "ExcludeFromDescription", "CacheOutput", "AddEndpointFilter",
    "AddEndpointFilterFactory", "ShortCircuit", "Finally", "Add",
    // the host
    "Build", "RunAsync", "Start", "StartAsync", "StopAsync", "WaitForShutdown", "WaitForShutdownAsync", "Dispose", "DisposeAsync",
];

/// Properties of an application object that lead to something that is not the request pipeline.
pub const OTHER_OBJECTS: &[&str] =
    &["Environment", "Configuration", "Services", "Logger", "Lifetime", "Urls", "ServerFeatures", "Properties", "ApplicationServices", "Request", "Response"];

/// The types of an application object and of what its calls give back.
pub const APP_TYPES: &[&str] = &[
    "WebApplication", "IApplicationBuilder", "IEndpointRouteBuilder", "RouteGroupBuilder", "IHost", "IEndpointConventionBuilder",
    "RouteHandlerBuilder", "IVersionedEndpointRouteBuilder", "ControllerActionEndpointConventionBuilder",
    "GrpcServiceEndpointConventionBuilder", "HubEndpointConventionBuilder",
];

/// The types of a builder whose `Build` gives an application.
pub const BUILDER_TYPES: &[&str] = &["WebApplicationBuilder", "IHostBuilder", "IWebHostBuilder"];

/// The calls on `WebApplication`, `WebHost` or `Host` that give a builder.
pub const BUILDER_FACTORIES: &[&str] = &["CreateBuilder", "CreateSlimBuilder", "CreateEmptyBuilder", "CreateDefaultBuilder", "CreateApplicationBuilder"];

/// The calls that make a content result from a content type given second or as `contentType:`.
pub const CONTENT_CALLS: &[&str] = &["Content", "Text", "File", "PhysicalFile", "VirtualFile", "Stream", "Bytes"];

/// Result types that carry a content type.
pub const CONTENT_RESULTS: &[&str] = &["ContentResult", "FileContentResult", "FileStreamResult", "PhysicalFileResult", "VirtualFileResult"];

/// The extensions of files that a browser is shown.
pub const PAGE_EXTENSIONS: &[&str] = &["cshtml", "razor", "html", "htm", "xhtml", "aspx", "ascx", "master"];

/// Words that a generated source would have to name to serve anything: an application or its
/// response, a page or a controller.
pub const WEB_WORDS: &[&str] = &[
    "html", "response", "httpcontext", "applicationbuilder", "webapplication", "webhost", "endpointroutebuilder", "routegroupbuilder",
    "controller", "pagemodel", "componentbase", "razor", "results",
];
