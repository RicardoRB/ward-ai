import "reflect-metadata";
import { NestFactory } from "@nestjs/core";
import { AppModule } from "./app.module.js";

const PORT = 3000;

/** Starts the HTTP server of the fixture's application on its port. */
async function bootstrap(): Promise<void> {
  const app = await NestFactory.create(AppModule);
  await app.listen(PORT);
}

bootstrap().catch((error: unknown) => {
  throw error;
});
