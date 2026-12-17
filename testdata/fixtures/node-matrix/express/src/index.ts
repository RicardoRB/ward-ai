import express from "express";

/** The HTTP app of the fixture: one route that reports the service is up. */
const app = express();

app.use((_request, response, next) => {
  response.setHeader("X-Frame-Options", "DENY");
  next();
});

app.get("/health", (_request, response) => {
  response.json({ status: "ok" });
});

export { app };
