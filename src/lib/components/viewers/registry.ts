// Viewers for data files, shared by `[[kind:path]]` embeds in text and by
// file outputs of engines (SPEC 4a output types). Add a kind here to make it
// render everywhere.

import type { Component } from "svelte";
import WaveformViewer from "./WaveformViewer.svelte";
import CsvFile from "./CsvFile.svelte";
import PdfFrame from "./PdfFrame.svelte";
import LogFile from "./LogFile.svelte";
import SpicePlot from "./SpicePlot.svelte";
import InkSvg from "./InkSvg.svelte";
import ScopeFile from "./ScopeFile.svelte";
import LogicFile from "./LogicFile.svelte";
import SParamFile from "./SParamFile.svelte";
import KicadFile from "./KicadFile.svelte";
import Model3d from "./Model3d.svelte";
import PcapFile from "./PcapFile.svelte";
import ReportFile from "./ReportFile.svelte";
import LtspiceFile from "./LtspiceFile.svelte";

export interface ViewerProps {
  notebook: string;
  src: string;
  resolve: (path: string) => string;
}

// Each viewer takes the props it needs from ViewerProps.
export const viewers: Record<string, Component<ViewerProps>> = {
  vcd: WaveformViewer as unknown as Component<ViewerProps>,
  waveform: WaveformViewer as unknown as Component<ViewerProps>,
  csv: CsvFile as unknown as Component<ViewerProps>,
  table: CsvFile as unknown as Component<ViewerProps>,
  pdf: PdfFrame as unknown as Component<ViewerProps>,
  log: LogFile as unknown as Component<ViewerProps>,
  report: ReportFile as unknown as Component<ViewerProps>,
  "spice-raw": SpicePlot as unknown as Component<ViewerProps>,
  spice: SpicePlot as unknown as Component<ViewerProps>,
  ltspice: LtspiceFile as unknown as Component<ViewerProps>,
  schematic: InkSvg as unknown as Component<ViewerProps>,
  scope: ScopeFile as unknown as Component<ViewerProps>,
  logic: LogicFile as unknown as Component<ViewerProps>,
  sparam: SParamFile as unknown as Component<ViewerProps>,
  kicad: KicadFile as unknown as Component<ViewerProps>,
  "3d": Model3d as unknown as Component<ViewerProps>,
  pcap: PcapFile as unknown as Component<ViewerProps>,
  touchstone: SParamFile as unknown as Component<ViewerProps>,
};
