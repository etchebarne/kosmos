/** Keeps the tail of a terminal stream while remembering how much came before it. */
export class JobOutputBuffer {
  readonly #limit: number;
  #output = "";
  #start = 0;

  constructor(limit: number) {
    this.#limit = limit;
  }

  /** Appends a chunk and returns the stream offset it began at. */
  append(data: string): number {
    const offset = this.#start + this.#output.length;
    this.#output += data;
    const overflow = this.#output.length - this.#limit;
    if (overflow > 0) {
      this.#output = this.#output.slice(overflow);
      this.#start += overflow;
    }
    return offset;
  }

  snapshot(): { readonly output: string; readonly outputStart: number } {
    return { output: this.#output, outputStart: this.#start };
  }
}
