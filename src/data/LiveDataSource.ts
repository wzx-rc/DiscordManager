import type { DataSource } from "./DataSource";
import type { EngineInfo } from "./types";
import { MockDataSource } from "./mock/MockDataSource";
import { EngineDataSource } from "./engine/EngineDataSource";

/**
 * Desktop app: real data from the engine once a server is connected and picked,
 * demo data before that (so the dashboard is never empty).
 */
export class LiveDataSource implements DataSource {
  private mock = new MockDataSource();
  private real = new EngineDataSource();
  private info: EngineInfo | null = null;
  private listeners = new Set<() => void>();

  constructor() {
    const refresh = () =>
      this.real
        .engine()
        .then((i) => {
          const was = this.live();
          this.info = i;
          if (was !== this.live()) this.listeners.forEach((l) => l());
        })
        .catch(() => undefined);
    void refresh();
    this.real.subscribe(() => {
      void refresh().then(() => this.listeners.forEach((l) => l()));
    });
    this.mock.subscribe(() => !this.live() && this.listeners.forEach((l) => l()));
    // Stats move with every message; refresh the dashboard now and then.
    setInterval(() => this.live() && this.listeners.forEach((l) => l()), 60_000);
  }

  private live() {
    return !!this.info?.connected && !!this.info.guildId && !this.info.needsGuild;
  }
  private get ds(): DataSource {
    return this.live() ? this.real : this.mock;
  }

  async engine(): Promise<EngineInfo> {
    const i = await this.real.engine();
    this.info = i;
    return this.live() ? i : { ...i, mode: "mock" };
  }

  servers = (...a: Parameters<DataSource["servers"]>) => this.ds.servers(...a);
  overview = (...a: Parameters<DataSource["overview"]>) => this.ds.overview(...a);
  channels = (...a: Parameters<DataSource["channels"]>) => this.ds.channels(...a);
  permissions = (...a: Parameters<DataSource["permissions"]>) => this.ds.permissions(...a);
  roles = (...a: Parameters<DataSource["roles"]>) => this.ds.roles(...a);
  activity = (...a: Parameters<DataSource["activity"]>) => this.ds.activity(...a);
  members = (...a: Parameters<DataSource["members"]>) => this.ds.members(...a);
  plans = (...a: Parameters<DataSource["plans"]>) => this.ds.plans(...a);
  suggestions = (...a: Parameters<DataSource["suggestions"]>) => this.ds.suggestions(...a);
  log = (...a: Parameters<DataSource["log"]>) => this.ds.log(...a);
  ask = (...a: Parameters<DataSource["ask"]>) => this.ds.ask(...a);
  approvePlan = (...a: Parameters<DataSource["approvePlan"]>) => this.ds.approvePlan(...a);
  rejectPlan = (...a: Parameters<DataSource["rejectPlan"]>) => this.ds.rejectPlan(...a);
  createPlan = (...a: Parameters<DataSource["createPlan"]>) => this.ds.createPlan(...a);
  snapshot = (...a: Parameters<DataSource["snapshot"]>) => this.ds.snapshot(...a);
  snapshots = (...a: Parameters<DataSource["snapshots"]>) => this.ds.snapshots(...a);
  restore = (...a: Parameters<DataSource["restore"]>) => this.ds.restore(...a);

  // Connection always goes to the real engine.
  connect = (t: string) => this.real.connect(t).finally(() => this.listeners.forEach((l) => l()));
  disconnect = () => this.real.disconnect().finally(() => this.listeners.forEach((l) => l()));
  guilds = () => this.real.guilds();
  selectGuild = (id: string) => this.real.selectGuild(id).finally(() => this.listeners.forEach((l) => l()));
  mcp = () => this.real.mcp();
  spamGuard = () => this.real.spamGuard();
  setSpamGuard = (on: boolean) => this.real.setSpamGuard(on).finally(() => this.listeners.forEach((l) => l()));

  subscribe(listener: () => void) {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }
}
