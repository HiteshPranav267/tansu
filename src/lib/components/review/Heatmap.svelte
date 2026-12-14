<script lang="ts">
  // Reviews per day over 12 weeks: one column a week, Monday on top.
  import { localToday, type DayCount } from "../../api";

  let { from, activity }: { from: string; activity: DayCount[] } = $props();

  interface Day {
    iso: string;
    date: Date;
    count: number;
    future: boolean;
  }

  const weeks = $derived.by(() => {
    const counts = new Map(activity.map((a) => [a.day, a.count]));
    const today = localToday();
    return Array.from({ length: 12 }, (_, w) =>
      Array.from({ length: 7 }, (_, d): Day => {
        const date = new Date(`${from}T00:00:00`);
        date.setDate(date.getDate() + w * 7 + d);
        const iso = localToday(date);
        return { iso, date, count: counts.get(iso) ?? 0, future: iso > today };
      }),
    );
  });

  const total = $derived(activity.reduce((n, a) => n + a.count, 0));
  const activeDays = $derived(activity.length);

  /** 0 = nothing, 1–4 = a little to a lot. */
  const level = (n: number) => (n === 0 ? 0 : n < 5 ? 1 : n < 15 ? 2 : n < 30 ? 3 : 4);
  const LEGEND = ["0", "1–4", "5–14", "15–29", "30+"];

  /** A month's name over the first week that starts in it. */
  function month(w: number): string {
    const m = weeks[w][0].date.getMonth();
    if (w > 0 && weeks[w - 1][0].date.getMonth() === m) return "";
    // A month with one week at the start would run into the next one's name.
    if (w === 0 && weeks[1]?.[0].date.getMonth() !== m) return "";
    return weeks[w][0].date.toLocaleDateString("en-GB", { month: "short" });
  }

  function label(d: Day): string {
    const day = d.date.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" });
    return `${day}: ${d.count === 0 ? "no reviews" : d.count === 1 ? "1 review" : `${d.count} reviews`}`;
  }

  let hover = $state<Day | null>(null);
  const summary = $derived(
    total ? `${total} ${total === 1 ? "review" : "reviews"} on ${activeDays} ${activeDays === 1 ? "day" : "days"}` : "No reviews yet",
  );
</script>

<div class="heat">
  <div class="grid" role="img" aria-label="Reviews in the last 12 weeks: {summary}">
    <span></span>
    {#each weeks as _, w (w)}<span class="month">{month(w)}</span>{/each}
    {#each ["Mon", "", "Wed", "", "Fri", "", "Sun"] as name, d (d)}
      <span class="weekday">{name}</span>
      {#each weeks as week (week[d].iso)}
        {@const day = week[d]}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <span
          class="day l{level(day.count)}"
          class:future={day.future}
          onpointerenter={() => (hover = day.future ? null : day)}
          onpointerleave={() => (hover = null)}
        ></span>
      {/each}
    {/each}
  </div>
  <div class="foot">
    <span class="readout">{hover ? label(hover) : summary}</span>
    <span class="legend">
      {#each LEGEND as range, l (l)}<i class="day l{l}" title="{range} reviews"></i>{/each}
      <span>30+ a day</span>
    </span>
  </div>
</div>

<style>
  .heat {
    max-width: 400px;
  }
  .grid {
    display: grid;
    grid-template-columns: 30px repeat(12, minmax(0, 1fr));
    gap: 3px;
    align-items: center;
  }
  .month,
  .weekday,
  .foot {
    font-family: var(--font-ui);
    font-size: 10px;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .month {
    overflow: visible;
    width: 0;
  }
  .day {
    height: 18px;
    border-radius: 1px;
    background: var(--surface-inset);
    box-shadow: inset 0 0 0 1px var(--hairline);
  }
  .day.future {
    visibility: hidden;
  }
  .grid .day:hover {
    outline: 1px solid var(--ink);
  }
  /* One hue, pale to full. */
  .day.l1,
  .day.l2,
  .day.l3,
  .day.l4 {
    box-shadow: none;
    background: color-mix(in srgb, var(--accent) var(--mix), var(--surface));
  }
  .day.l1 {
    --mix: 25%;
  }
  .day.l2 {
    --mix: 50%;
  }
  .day.l3 {
    --mix: 75%;
  }
  .day.l4 {
    --mix: 100%;
  }
  .foot {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 10px;
    padding-left: 33px;
  }
  .readout {
    color: var(--ink);
  }
  .legend {
    display: flex;
    align-items: center;
    gap: 3px;
  }
  .legend .day {
    width: 11px;
    height: 11px;
  }
  .legend span {
    margin-left: 4px;
  }
</style>
