import { getContext, setContext } from "svelte";
import type { Card, Group } from "../domain/types";

export interface CanvasInteraction {
  readonly selectedCardId: string | null;
  readonly selectedGroupId: string | null;
  readonly editingCardId: string | null;
  readonly editingGroupId: string | null;
  readonly dropTargetGroupId: string | null;
  readonly dropRejectedGroupId: string | null;
  readonly schedulePopoverCardId: string | null;
  editCard(card: Card): void;
  editGroup(group: Group): void;
  closeCardEditor(): void;
  closeGroupEditor(): void;
  cardPointerDown(event: PointerEvent, card: Card): void;
  groupPointerDown(event: PointerEvent, group: Group): void;
  wrapWidthPointerDown(event: PointerEvent, group: Group): void;
  resizeCardPointerDown(event: PointerEvent, card: Card): void;
  openUrl(url: string): void;
  pickImage(cardId: string): void;
  openLightbox(cardId: string): void;
  toggleImageFit(card: Card): void;
  startScheduleDrag(card: Card, clientX: number, clientY: number): void;
  badgeClick(dayId: string, entryId: string | null): void;
  openSchedulePopover(cardId: string): void;
  closeSchedulePopover(): void;
}

const CANVAS_CONTEXT = Symbol("CanvasInteraction");

export function setCanvasContext(interaction: CanvasInteraction): CanvasInteraction {
  setContext(CANVAS_CONTEXT, interaction);
  return interaction;
}

export function useCanvas(): CanvasInteraction {
  const interaction = getContext<CanvasInteraction | undefined>(CANVAS_CONTEXT);
  if (!interaction) throw new Error("CanvasInteraction is unavailable outside Canvas");
  return interaction;
}
