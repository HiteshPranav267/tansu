// The vault's formula & constants library (`.tansu/library.toml` plus the
// built-in constants), for {{q}} hover cards. Re-read when it may have changed.

import { api, type LibEntry } from "../api";

const FRESH_MS = 5000;

class Library {
  entries = $state<LibEntry[]>([]);
  problems = $state<string[]>([]);
  private at = 0;
  private loading: Promise<void> | null = null;

  /** Load if missing or older than a few seconds (the file may have been edited). */
  ensure(): Promise<void> {
    if (Date.now() - this.at < FRESH_MS) return Promise.resolve();
    this.loading ??= api
      .getLibrary()
      .then((r) => {
        this.entries = r.entries;
        this.problems = r.problems;
        this.at = Date.now();
      })
      .catch(() => {})
      .finally(() => (this.loading = null));
    return this.loading;
  }

  get(key: string): LibEntry | undefined {
    return this.entries.find((e) => e.key === key);
  }
}

export const library = new Library();
