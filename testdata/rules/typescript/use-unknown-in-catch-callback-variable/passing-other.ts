import { z } from "schema-package";
import { task } from "queue-package";

export const name = z.string().catch((ctx) => ctx.input);
export const count = z.number().catch(function (ctx) {
  return 0;
});

task.catch((error) => log(error));
task.then(done, (error) => log(error));
declare const unsure: unknown;
(unsure as any).catch((error) => log(error));

class Channel {
  catch(handler: (context: Context) => void) {
    return this;
  }
  then(first: () => void, second: (context: Context) => void) {
    return this;
  }
}

new Channel().catch((context) => log(context));
new Channel().then(done, (context) => log(context));

export function listen(channel: Channel, either: Channel | Promise<void>) {
  channel.catch((context) => log(context));
  either.catch((context) => log(context));
  channel.then(done, (context) => log(context));
}
