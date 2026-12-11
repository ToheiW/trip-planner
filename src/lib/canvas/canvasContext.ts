import { getContext, setContext } from "svelte";
import type { Card, DeleteCardMode, Group } from "../domain/types";

export interface CanvasInteraction {
  readonly zoom: number;
  readonly hasSelection: boolean;
  readonly selectedCardId: string | null;
  readonly selectedGroupId: string | null;
  readonly editingCardId: string | null;
  readonly editingGroupId: string | null;
  readonly dropTargetGroupId: string | null;
  readonly dropRejectedGroupId: string | null;
  readonly schedulePopoverCardId: string | null;
  readonly categoryPopoverCardId: string | null;
  readonly lightboxCard: Card | null;
  readonly pendingDeleteCard: Card | null;
  readonly spacePanActive: boolean;
  addBlankCard(): Promise<void>;
  addGroup(): Promise<void>;
  importImages(): Promise<void>;
  zoomIn(): void;
  zoomOut(): void;
  fitAll(shouldPersist?: boolean): void;
  deleteSelected(): Promise<void>;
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
  closeLightbox(): void;
  cancelPendingDelete(): void;
  confirmDeleteCard(cardId: string, mode?: DeleteCardMode): Promise<void>;
  toggleImageFit(card: Card): void;
  startScheduleDrag(card: Card, clientX: number, clientY: number): void;
  badgeClick(dayId: string, entryId: string | null): void;
  openSchedulePopover(cardId: string): void;
  closeSchedulePopover(): void;
  openCategoryPopover(cardId: string): void;
  closeCategoryPopover(): void;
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
