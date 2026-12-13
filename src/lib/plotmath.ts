// Small helpers shared by plots.

/** Phase in degrees without 360° jumps between neighbouring points. */
export function unwrapPhase(deg: number[]): number[] {
  let offset = 0;
  let prev = deg[0] ?? 0;
  return deg.map((d) => {
    while (d + offset - prev > 180) offset -= 360;
    while (d + offset - prev < -180) offset += 360;
    prev = d + offset;
    return prev;
  });
}
