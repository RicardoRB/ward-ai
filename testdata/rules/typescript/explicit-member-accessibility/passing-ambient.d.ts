declare module "lib" {
  export class Handler {
    afterRendered?(): void;
    beforeRendered(): void;
    name: string;
  }
}

export declare class Server {
  port: number;
  static create(): Server;
}

export class Client {
  close(): void;
}
