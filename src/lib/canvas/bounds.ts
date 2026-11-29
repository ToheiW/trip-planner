import rawBounds from "../../../canvas-bounds.json";

export interface NumericRange {
  readonly min: number;
  readonly max: number;
}

export interface CanvasBounds {
  readonly zoom: NumericRange;
  readonly cardWidth: NumericRange;
  readonly cardImageHeight: NumericRange;
  readonly groupWrapWidth: NumericRange;
}

export const CANVAS_BOUNDS: CanvasBounds = rawBounds;

function clamp(value: number, range: NumericRange): number {
  return Math.min(range.max, Math.max(range.min, value));
}

export function clampZoom(value: number): number {
  return clamp(Math.round(value * 100) / 100, CANVAS_BOUNDS.zoom);
}

export function clampCardWidth(value: number): number {
  return clamp(value, CANVAS_BOUNDS.cardWidth);
}

export function clampCardImageHeight(value: number): number {
  return clamp(value, CANVAS_BOUNDS.cardImageHeight);
}

export function clampGroupWrapWidth(value: number): number {
  return clamp(value, CANVAS_BOUNDS.groupWrapWidth);
}
