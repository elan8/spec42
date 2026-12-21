/** Runs at most one build at a time and publishes only the latest requested revision. */
export class Doc42LiveBuild<T> {
  private revision = 0;
  private timer?: ReturnType<typeof setTimeout>;
  private running = false;
  private disposed = false;
  private readonly cancellation = new AbortController();

  constructor(private readonly callbacks: {
    build(signal: AbortSignal): Promise<T>;
    publish(result: T): void;
    discard(result: T): void;
    updating(): void;
    failed(error: unknown): void;
  }, private readonly delay = 400) {}

  request(): void {
    if (this.disposed) return;
    this.revision++;
    this.callbacks.updating();
    this.schedule();
  }

  private schedule(): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = undefined;
      if (!this.running) void this.run();
    }, this.delay);
  }

  private async run(): Promise<void> {
    if (this.disposed) return;
    this.running = true;
    const revision = this.revision;
    try {
      const result = await this.callbacks.build(this.cancellation.signal);
      if (this.disposed || revision !== this.revision) this.callbacks.discard(result);
      else this.callbacks.publish(result);
    } catch (error) {
      if (!this.disposed && revision === this.revision) this.callbacks.failed(error);
    } finally {
      this.running = false;
      if (!this.disposed && revision !== this.revision && !this.timer) this.schedule();
    }
  }

  dispose(): void {
    this.disposed = true;
    clearTimeout(this.timer);
    this.cancellation.abort();
  }
}
