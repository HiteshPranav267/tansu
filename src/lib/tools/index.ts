// All calculators, by id. The id is also the cell's language: ```converter

import type { Tool } from "./core";
import { converter, perunit } from "./power";
import { battery, motor, transformer } from "./machines";
import { filter } from "./filter";
import { antenna, comms } from "./comms";
import { device } from "./devices";
import { colours, convert, divider, microstrip, standard, trace, wire } from "./quick";

export const TOOLS: Tool[] = [
  trace, microstrip, divider, standard, colours, wire, convert,
  converter, perunit, motor, transformer, battery,
  filter, comms, antenna, device,
];

export const toolFor = (id: string): Tool | undefined => TOOLS.find((t) => t.id === id.toLowerCase());
