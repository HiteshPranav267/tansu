// Flashcards: what is due, the running session, and the mistake log's data.
// The schedule itself is worked out in Rust (src-tauri/src/review/).

import { api, localToday, type CardItem, type ReviewOverview } from "../api";
import { app } from "./app.svelte";

/** A set of cards to review: everything, or one workspace, tag or notebook. */
export type Deck = { kind: "all" } | { kind: "workspace" | "tag" | "note"; name: string };

export type Grade = 1 | 2 | 3 | 4;

/** Always offered when filing a wrong answer, next to the types already in use. */
const MISTAKE_TYPES = ["concept", "formula", "signs", "units", "careless"];

export function inDeck(c: CardItem, deck: Deck): boolean {
  if (deck.kind === "workspace") return c.workspace === deck.name;
  if (deck.kind === "tag") return c.tags.includes(deck.name);
  if (deck.kind === "note") return c.path === deck.name;
  return true;
}

/** One sitting. The card on show is `queue[0]`. */
class Session {
  queue = $state<CardItem[]>([]);
  /** Cards answered right and put away. */
  done = $state(0);
  total = 0;
  flipped = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);
  /** The last wrong answer, waiting for a mistake type. */
  wrong = $state<CardItem | null>(null);

  constructor(cards: CardItem[]) {
    this.queue = cards;
    this.total = cards.length;
  }
}

class ReviewStore {
  data = $state<ReviewOverview | null>(null);
  error = $state<string | null>(null);
  session = $state<Session | null>(null);
  tab = $state<"bench" | "mistakes">("bench");
  private day = "";

  readonly cards = $derived(this.data?.cards ?? []);
  readonly due = $derived(this.cards.filter((c) => c.isDue));

  /** Types seen in traps and earlier mistakes, then the usual ones. */
  readonly mistakeTypes = $derived.by(() => {
    const used = [
      ...(this.data?.traps.flatMap((t) => t.trap.tags.slice(0, 1)) ?? []),
      ...this.cards.flatMap((c) => (c.mistake ? [c.mistake] : [])),
    ];
    return [...new Set([...MISTAKE_TYPES, ...used])];
  });

  async load() {
    try {
      this.day = localToday();
      this.data = await api.reviewOverview(this.day);
      this.error = null;
    } catch (e) {
      this.error = String(e);
    }
  }

  clear() {
    this.data = null;
    this.session = null;
  }

  /** The window came back into view: a new day brings new due cards. */
  onFocus() {
    if (this.data && this.day !== localToday()) this.load();
  }

  async start(deck: Deck = { kind: "all" }) {
    if (this.session) return;
    try {
      await app.session?.flush(); // cards just typed should be on disk
    } catch (e) {
      app.error = String(e);
      return;
    }
    await this.load();
    // Longest overdue first, new cards last.
    const cards = this.due
      .filter((c) => inDeck(c, deck))
      .sort((a, b) => (a.due ?? "9999").localeCompare(b.due ?? "9999"));
    this.session = new Session(cards);
  }

  close() {
    this.session = null;
    this.load();
  }

  flip() {
    if (this.session?.queue.length) this.session.flipped = !this.session.flipped;
  }

  async grade(grade: Grade) {
    const s = this.session;
    const card = s?.queue[0];
    if (!s || !card || !s.flipped || s.busy) return;
    s.busy = true;
    try {
      const after = await api.gradeCard(card.path, card.key, grade, localToday());
      if (this.data) this.data.cards = this.data.cards.map((c) => (c.id === card.id ? after : c));
      const rest = s.queue.slice(1);
      s.flipped = false;
      if (grade === 1) {
        s.wrong = after;
        s.queue = [...rest, after]; // comes round again at the end
      } else {
        s.wrong = null;
        s.queue = rest;
        s.done++;
      }
      s.error = null;
    } catch (e) {
      s.error = String(e);
    } finally {
      s.busy = false;
    }
  }

  /** Leave a card out of this sitting (its notebook changed meanwhile). */
  skip() {
    const s = this.session;
    if (!s?.queue.length) return;
    s.queue = s.queue.slice(1);
    s.total--;
    s.flipped = false;
    s.error = null;
  }

  async tagMistake(type: string) {
    const s = this.session;
    const card = s?.wrong;
    if (!s || !card) return;
    try {
      await api.tagMistake(card.path, card.key, type, localToday());
      s.wrong = null;
    } catch (e) {
      s.error = String(e);
    }
  }
}

export const review = new ReviewStore();

/** "today", "1 day", "3 weeks", "4 months": how long until a card returns. */
export function intervalLabel(days: number): string {
  const n = (v: number, unit: string) => `${v} ${unit}${v === 1 ? "" : "s"}`;
  if (days === 0) return "today";
  if (days < 14) return n(days, "day");
  if (days < 60) return n(Math.round(days / 7), "week");
  if (days < 730) return n(Math.round(days / 30.4), "month");
  return n(Math.round(days / 365), "year");
}
