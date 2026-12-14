// Phone sync. On the phone: pairing and the Sync button. On the computer:
// the switch and the list of paired phones.

import { api, type PhoneSync, type SyncReport, type SyncStatus } from "../api";
import { isPhone, listen } from "../bridge";
import { app } from "./app.svelte";

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

class SyncStore {
  /** Phone. */
  status = $state<SyncStatus | null>(null);
  progress = $state<{ done: number; all: number } | null>(null);
  report = $state<SyncReport | null>(null);
  /** Computer. */
  desk = $state<PhoneSync | null>(null);
  code = $state<string | null>(null);

  busy = $state(false);
  error = $state<string | null>(null);

  async init() {
    if (isPhone) {
      await listen<{ done: number; all: number }>("sync-progress", (p) => (this.progress = p));
    } else {
      // A phone has just paired, or finished a sync.
      await listen("phone-sync", async () => {
        const before = this.desk?.phones.length ?? 0;
        await this.load();
        if ((this.desk?.phones.length ?? 0) > before) this.code = null;
      });
    }
    await this.load();
  }

  async load() {
    try {
      if (isPhone) this.status = await api.syncStatus();
      else this.desk = await api.phoneSync();
    } catch (e) {
      this.error = String(e);
    }
  }

  private async work(run: () => Promise<void>) {
    if (this.busy) return;
    this.busy = true;
    this.error = null;
    try {
      await run();
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
      this.progress = null;
    }
  }

  // ---- phone ----

  pair(address: string, code: string) {
    return this.work(async () => {
      const tablet = Math.min(screen.width, screen.height) >= 600;
      this.status = await api.pairComputer(address, code, tablet ? "Tablet" : "Phone");
      this.report = null;
    });
  }

  setAddress(address: string) {
    return this.work(async () => {
      this.status = await api.setComputerAddress(address);
    });
  }

  unpair() {
    app.dialog = {
      kind: "confirm",
      title: "Forget this computer?",
      note: "The notes on this phone stay. To sync again you will need a new code from the computer.",
      ok: "Forget",
      run: () => this.work(async () => void (this.status = await api.unpairComputer())),
    };
  }

  sync(sure = false): Promise<void> {
    return this.work(async () => {
      await app.session?.flush();
      this.report = null;
      try {
        const r = await api.syncNow(sure);
        if (r.wouldDelete !== null) {
          app.dialog = {
            kind: "confirm",
            title: `Delete ${plural(r.wouldDelete, "file")}?`,
            note: "More than half of the notes on one side were deleted since the last sync. Going on deletes them on the other side too; they are kept in the vault's .tansu/trash folder.",
            ok: "Sync and delete",
            run: () => this.sync(true),
          };
        } else this.report = r;
      } finally {
        await this.load();
      }
    });
  }

  /** One line about the last sync, e.g. `3 received, 1 sent`. */
  get summary(): string {
    const r = this.report;
    if (!r) return "";
    const parts = [
      r.pulled ? `${r.pulled} received` : "",
      r.pushed ? `${r.pushed} sent` : "",
      r.deleted ? `${r.deleted} deleted` : "",
    ].filter(Boolean);
    return parts.length ? parts.join(", ") : "Everything was already the same";
  }

  // ---- computer ----

  setOn(on: boolean) {
    return this.work(async () => {
      this.code = null;
      this.desk = await api.setPhoneSync(on);
    });
  }

  newCode() {
    return this.work(async () => {
      this.code = await api.pairingCode();
    });
  }

  forget(id: string, name: string) {
    app.dialog = {
      kind: "confirm",
      title: `Remove ${name}?`,
      note: "It can't sync any more. Notes already on it stay there.",
      ok: "Remove",
      run: () => this.work(async () => void (this.desk = await api.forgetPhone(id))),
    };
  }
}

export const sync = new SyncStore();
