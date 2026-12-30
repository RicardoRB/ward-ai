class Promise<T> {
  catch(handler: (context: T) => void) {
    return this;
  }
}

export function make(value: Promise<string>) {
  value.catch((context) => log(context));
  new Promise<string>().catch((context) => log(context));
}
