// How the pages talk to Rust. In the computer app that is Tauri. The phone
// app has a small native shell instead, which puts `window.__host` on the page
// before anything else runs; calls, events and vault files then go through it.

import * as core from "@tauri-apps/api/core";
import * as events from "@tauri-apps/api/event";

interface Host {
  platform: "ios" | "android" | "browser";
  /** JSON in, JSON out: `{"ok": …}` or `{"err": "…"}`. */
  call(cmd: string, args: string): Promise<string>;
  /** Match the system bars to the app. */
  theme?(name: string): void;
  /** Show a vault file in the system's own viewer. */
  open?(file: string): void;
  copy?(text: string): Promise<unknown>;
}

const host = (globalThis as { __host?: Host }).__host;

/** Running inside the phone or tablet app. */
export const isPhone = !!host;
export const platform = host?.platform ?? "desktop";

type Args = Record<string, unknown>;

async function viaHost<T>(cmd: string, args: Args): Promise<T> {
  const reply = JSON.parse(await host!.call(cmd, JSON.stringify(args))) as { ok?: T; err?: string };
  if (reply.err !== undefined) throw reply.err; // plain text, as with Tauri
  const bytes = (reply.ok as { $bytes?: string } | null)?.$bytes;
  return bytes === undefined ? (reply.ok as T) : (fromBase64(bytes).buffer as T);
}

export function invoke<T>(cmd: string, args: Args = {}): Promise<T> {
  return host ? viaHost<T>(cmd, args) : core.invoke<T>(cmd, args);
}

/** Save raw bytes next to a notebook; Tauri takes them without JSON around. */
export function sendBytes(notebook: string, filename: string, bytes: Uint8Array): Promise<string> {
  if (host) return viaHost("save_asset_bytes", { notebook, filename, data: toBase64(bytes) });
  return core.invoke<string>("save_asset_bytes", bytes, {
    headers: { "x-notebook": encodeURIComponent(notebook), "x-filename": encodeURIComponent(filename) },
  });
}

/** The address of a vault file, for `<img>` and friends. */
export function vaultUrl(rel: string): string {
  return host ? `/vault/${rel.split("/").map(encodeURIComponent).join("/")}` : core.convertFileSrc(rel, "vault");
}

export const setHostTheme = (name: string) => host?.theme?.(name);
/** Open a `vaultUrl` in the system's viewer; null where the page can show it. */
export const openOutside = host?.open
  ? (url: string) => host.open!(decodeURIComponent(url.split(/[?#]/)[0]).replace("/vault/", ""))
  : null;

export async function copyText(text: string): Promise<void> {
  await (host?.copy ? host.copy(text) : navigator.clipboard.writeText(text));
}

type Handler = (payload: unknown) => void;
const handlers = new Map<string, Set<Handler>>();
let waiting = false;

/** The shells can't push, so one call is always waiting for the next events. */
async function waitForEvents() {
  if (waiting) return;
  waiting = true;
  for (;;) {
    try {
      for (const e of await viaHost<{ event: string; payload: unknown }[]>("next_events", {})) {
        for (const h of handlers.get(e.event) ?? []) h(e.payload);
      }
    } catch {
      await new Promise((r) => setTimeout(r, 1000)); // the app was asleep
    }
  }
}

/** Call `handler` for every event; returns a function that stops it. */
export async function listen<T>(event: string, handler: (payload: T) => void): Promise<() => void> {
  if (!host) return events.listen<T>(event, (e) => handler(e.payload));
  const set = handlers.get(event) ?? new Set();
  handlers.set(event, set.add(handler as Handler));
  void waitForEvents();
  return () => set.delete(handler as Handler);
}

export function toBase64(bytes: Uint8Array): string {
  let s = "";
  // In pieces: one huge argument list would overflow the stack.
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

export function fromBase64(text: string): Uint8Array {
  const s = atob(text);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}
