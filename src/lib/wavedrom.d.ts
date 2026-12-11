// WaveDrom ships without TypeScript types; this is the small part we use.
declare module "wavedrom" {
  type Onml = [string, Record<string, unknown>, ...unknown[]];
  const wavedrom: {
    renderAny(index: number, source: unknown, skin: unknown): Onml;
    waveSkin: unknown;
    onml: { stringify(tree: Onml): string };
  };
  export default wavedrom;
}
