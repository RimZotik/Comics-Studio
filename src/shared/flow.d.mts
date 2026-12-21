import type { Card } from "./index";
export function sources(cards: Card[], current?: string): Card[];
export function nextStep(stage: string | undefined, hasCover: boolean): string;
export function wheel(
  x: number,
  y: number,
  grid: boolean,
  zoom: number,
): number;
