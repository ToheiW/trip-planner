import { untrack } from "svelte";
import type {
  Card,
  DeleteCardMode,
  Group,
  UpdateTripCameraInput,
} from "../domain/types";
import type { PreviewSession, VaultState } from "../state/VaultState.svelte";
import {
  clampCardImageHeight,
  clampCardWidth,
  clampGroupWrapWidth,
  clampZoom,
} from "./bounds";
import type { CanvasInteraction } from "./canvasContext";
import { isEditableTarget } from "./clipboard";
import type { CanvasGeometryAdapter } from "./geometry";
import { GROUP_COLORS, isGroupDescendant } from "./groups";

export interface CanvasDropInput {
  clientX: number;
  clientY: number;
  dataTransfer?: { files?: ArrayLike<File> | null } | null;
  preventDefault?: () => void;
}

export interface CanvasWheelInput {
  deltaX: number;
  deltaY: number;
  ctrlKey: boolean;
  metaKey: boolean;
  clientX: number;
  clientY: number;
  preventDefault?: () => void;
}

export interface CanvasPointerInput {
  button?: number;
  clientX: number;
  clientY: number;
  target?: EventTarget | null;
  stopPropagation?: () => void;
  preventDefault?: () => void;
}

export interface CanvasKeyInput {
  key: string;
  code?: string;
  metaKey?: boolean;
  ctrlKey?: boolean;
  target?: EventTarget | null;
  preventDefault?: () => void;
}

export type CanvasGestureState =
  | { kind: "idle" }
  | {
      kind: "pan";
      startClientX: number;
      startClientY: number;
      origPanX: number;
      origPanY: number;
      moved: boolean;
    }
  | {
      kind: "dragCard";
      cardId: string;
      hasImage: boolean;
      startClientX: number;
      startClientY: number;
      origPosX: number;
      origPosY: number;
      origGroupId: string | null;
      moved: boolean;
      preview: PreviewSession<Card>;
    }
  | {
      kind: "dragGroup";
      groupId: string;
      startClientX: number;
      startClientY: number;
      origPosX: number;
      origPosY: number;
      origParentGroupId: string | null;
      moved: boolean;
      preview: PreviewSession<Group>;
    }
  | {
      kind: "resizeCard";
      cardId: string;
      startClientX: number;
      startClientY: number;
      origWidth: number;
      origImageHeight: number;
      moved: boolean;
      preview: PreviewSession<Card>;
    }
  | {
      kind: "resizeGroupWrapWidth";
      groupId: string;
      startClientX: number;
      origWidth: number;
      moved: boolean;
      preview: PreviewSession<Group>;
    }
  | {
      kind: "committing";
      token: number;
    };

function isSpaceKey(event: CanvasKeyInput): boolean {
  return event.code === "Space" || event.key === " ";
}

const CAMERA_PERSIST_DEBOUNCE_MS = 80;
const DEFAULT_GROUP_WRAP_WIDTH = 480;

export class CanvasController implements CanvasInteraction {
  panX = $state(0);
  panY = $state(0);
  zoom = $state(1);

  selectedCardId = $state<string | null>(null);
  selectedGroupId = $state<string | null>(null);
  editingCardId = $state<string | null>(null);
  editingGroupId = $state<string | null>(null);
  dropTargetGroupId = $state<string | null>(null);
  dropRejectedGroupId = $state<string | null>(null);
  schedulePopoverCardId = $state<string | null>(null);
  categoryPopoverCardId = $state<string | null>(null);
  lightboxCardId = $state<string | null>(null);
  pendingDeleteCard = $state<Card | null>(null);
  spacePanActive = $state(false);

  private gesture = $state<CanvasGestureState>({ kind: "idle" });
  private gestureToken = 0;
  private observedTripId: string | null = null;
  private syncedTripId: string | null = null;
  private cleanupEffects: (() => void) | null = null;
  private cameraSaveTimer: ReturnType<typeof setTimeout> | null = null;
  private pendingCameraSnapshot: UpdateTripCameraInput | null = null;
  private suppressNextImageClick = false;
  private disposed = false;

  constructor(
    readonly vault: VaultState,
    readonly geometry: CanvasGeometryAdapter
  ) {
    this.cleanupEffects = $effect.root(() => {
      $effect(() => {
        this.syncTripLifecycle();
      });
      $effect(() => {
        this.reconcileStaleSelection();
      });
      $effect(() => {
        const isEditing =
          this.editingCardId !== null ||
          this.editingGroupId !== null ||
          this.schedulePopoverCardId !== null ||
          this.categoryPopoverCardId !== null;
        untrack(() => this.vault.setInlineEditing("canvas", isEditing));
      });
    });
  }

  get hasSelection(): boolean {
    return this.selectedCardId !== null || this.selectedGroupId !== null;
  }

  get lightboxCard(): Card | null {
    return this.vault.cards.find((card) => card.id === this.lightboxCardId) ?? null;
  }

  get isPanning(): boolean {
    return this.gesture.kind === "pan";
  }

  get gestureKind(): CanvasGestureState["kind"] {
    return this.gesture.kind;
  }

  syncTripLifecycle(): void {
    const activeTripId = this.vault.activeTripId;
    const loadedTripId = this.vault.loadedTripId;
    const activeTrip = this.vault.activeTrip;

    untrack(() => {
      if (activeTripId !== this.observedTripId) {
        this.flushPendingCameraSave();
        this.cancelActiveGesture({ abortCommitting: true, resetSpacePan: true });
        this.resetTransientUiState();
        this.observedTripId = activeTripId;
        this.syncedTripId = null;
        if (!activeTripId) {
          this.panX = 0;
          this.panY = 0;
          this.zoom = 1;
        }
      }

      if (!activeTrip || loadedTripId !== activeTrip.id) {
        return;
      }

      if (this.syncedTripId === activeTrip.id) {
        return;
      }

      this.syncedTripId = activeTrip.id;
      const cachedCamera = this.vault.getCachedCanvasCamera(activeTrip.id);
      if (cachedCamera) {
        this.panX = cachedCamera.panX;
        this.panY = cachedCamera.panY;
        this.zoom = clampZoom(cachedCamera.zoom);
      } else if (activeTrip.cameraInitialized) {
        this.panX = activeTrip.cameraX;
        this.panY = activeTrip.cameraY;
        this.zoom = clampZoom(activeTrip.cameraZoom);
      } else if (this.vault.rootCards.length > 0 || this.vault.rootGroups.length > 0) {
        this.fitAll(false);
      } else {
        this.panX = 0;
        this.panY = 0;
        this.zoom = 1;
      }
    });
  }

  private resetTransientUiState(): void {
    this.selectedCardId = null;
    this.selectedGroupId = null;
    this.editingCardId = null;
    this.editingGroupId = null;
    this.dropTargetGroupId = null;
    this.dropRejectedGroupId = null;
    this.schedulePopoverCardId = null;
    this.categoryPopoverCardId = null;
    this.lightboxCardId = null;
    this.pendingDeleteCard = null;
    this.suppressNextImageClick = false;
    this.syncInlineEditingState();
  }

  private syncInlineEditingState(): void {
    this.vault.setInlineEditing(
      "canvas",
      this.editingCardId !== null ||
        this.editingGroupId !== null ||
        this.schedulePopoverCardId !== null ||
        this.categoryPopoverCardId !== null
    );
  }

  private reconcileStaleSelection(): void {
    const cards = this.vault.cards;
    const groups = this.vault.groups;
    const activeTripId = this.vault.activeTripId;
    const loadedTripId = this.vault.loadedTripId;

    untrack(() => {
      if (!activeTripId || loadedTripId !== activeTripId) return;

      const cardIds = new Set(cards.map((card) => card.id));
      const groupIds = new Set(groups.map((group) => group.id));

      if (this.selectedCardId !== null && !cardIds.has(this.selectedCardId)) {
        this.selectedCardId = null;
      }
      if (this.selectedGroupId !== null && !groupIds.has(this.selectedGroupId)) {
        this.selectedGroupId = null;
      }
      if (this.schedulePopoverCardId !== null && !cardIds.has(this.schedulePopoverCardId)) {
        this.schedulePopoverCardId = null;
      }
      if (this.categoryPopoverCardId !== null && !cardIds.has(this.categoryPopoverCardId)) {
        this.categoryPopoverCardId = null;
      }
      if (this.lightboxCardId !== null && !cardIds.has(this.lightboxCardId)) {
        this.lightboxCardId = null;
      }
      if (this.pendingDeleteCard !== null && !cardIds.has(this.pendingDeleteCard.id)) {
        this.pendingDeleteCard = null;
      }
    });
  }

  clientToWorld(clientX: number, clientY: number): { x: number; y: number } {
    const rect = this.geometry.measureSurface();
    const localX = clientX - rect.left;
    const localY = clientY - rect.top;
    return {
      x: Math.round(((localX - this.panX) / this.zoom) * 100) / 100,
      y: Math.round(((localY - this.panY) / this.zoom) * 100) / 100,
    };
  }

  getCenterWorld(): { x: number; y: number } {
    const { width, height } = this.geometry.measureSurface();
    return {
      x: Math.round((width / 2 - this.panX) / this.zoom - 120),
      y: Math.round((height / 2 - this.panY) / this.zoom - 60),
    };
  }

  setPan(panX: number, panY: number): void {
    this.panX = Math.round(panX);
    this.panY = Math.round(panY);
  }

  private isCameraReadyForActiveTrip(): boolean {
    const tripId = this.vault.activeTripId;
    return (
      tripId !== null &&
      this.vault.loadedTripId === tripId &&
      this.syncedTripId === tripId
    );
  }

  private flushPendingCameraSaveForOtherTrip(currentTripId: string | null): void {
    if (this.pendingCameraSnapshot && this.pendingCameraSnapshot.tripId !== currentTripId) {
      this.flushPendingCameraSave();
    }
  }

  handleCanvasWheel(event: CanvasWheelInput): void {
    event.preventDefault?.();
    if (!this.isCameraReadyForActiveTrip()) return;
    if (event.ctrlKey || event.metaKey) {
      const rect = this.geometry.measureSurface();
      const cursorX = event.clientX - rect.left;
      const cursorY = event.clientY - rect.top;
      const worldX = (cursorX - this.panX) / this.zoom;
      const worldY = (cursorY - this.panY) / this.zoom;
      const factor = Math.exp(-event.deltaY * 0.005);
      const nextZoom = clampZoom(this.zoom * factor);
      this.zoom = nextZoom;
      this.panX = Math.round(cursorX - worldX * nextZoom);
      this.panY = Math.round(cursorY - worldY * nextZoom);
    } else {
      this.panX = Math.round(this.panX - event.deltaX);
      this.panY = Math.round(this.panY - event.deltaY);
    }
    this.scheduleCameraPersist();
  }

  private beginPan(clientX: number, clientY: number): void {
    if (this.gesture.kind !== "idle" || !this.isCameraReadyForActiveTrip()) return;
    this.gesture = {
      kind: "pan",
      startClientX: clientX,
      startClientY: clientY,
      origPanX: this.panX,
      origPanY: this.panY,
      moved: false,
    };
  }

  private isPanOverrideEvent(event: CanvasPointerInput): boolean {
    const button = event.button ?? 0;
    return button === 1 || (this.spacePanActive && button === 0);
  }

  private prepareItemPointerDown(
    event: CanvasPointerInput,
    options: { editing?: boolean; interactiveSelector?: string } = {}
  ): boolean {
    this.suppressNextImageClick = false;
    if (this.isPanOverrideEvent(event)) {
      event.preventDefault?.();
      event.stopPropagation?.();
      this.beginPan(event.clientX, event.clientY);
      return false;
    }
    if ((event.button ?? 0) !== 0) return false;
    event.stopPropagation?.();
    if (this.gesture.kind !== "idle") return false;
    if (options.editing) return false;
    if (options.interactiveSelector) {
      const target = event.target as HTMLElement | null | undefined;
      if (
        target &&
        typeof target.closest === "function" &&
        target.closest(options.interactiveSelector)
      ) {
        return false;
      }
    }
    return true;
  }

  handleCanvasPointerDown(event: CanvasPointerInput): void {
    this.suppressNextImageClick = false;
    if (this.isPanOverrideEvent(event)) {
      event.preventDefault?.();
      this.beginPan(event.clientX, event.clientY);
      return;
    }
    if ((event.button ?? 0) !== 0) return;
    if (this.gesture.kind !== "idle" || !this.isCameraReadyForActiveTrip()) return;
    this.clearSelectionAndEditors();
    this.beginPan(event.clientX, event.clientY);
  }

  cardPointerDown(event: CanvasPointerInput, card: Card): void {
    if (
      !this.prepareItemPointerDown(event, {
        editing: this.editingCardId === card.id,
        interactiveSelector: "button, a, input, textarea, select",
      })
    ) {
      return;
    }

    const currentCard = this.vault.cards.find((item) => item.id === card.id);
    if (!currentCard) return;

    this.selectCard(currentCard.id);
    const preview = this.vault.beginCardPreview(currentCard.id);
    this.gesture = {
      kind: "dragCard",
      cardId: currentCard.id,
      hasImage: currentCard.imagePath !== null,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origPosX: currentCard.posX,
      origPosY: currentCard.posY,
      origGroupId: currentCard.groupId,
      moved: false,
      preview,
    };
  }

  groupPointerDown(event: CanvasPointerInput, group: Group): void {
    if (
      !this.prepareItemPointerDown(event, {
        editing: this.editingGroupId === group.id,
        interactiveSelector: "button, a, input, textarea, select, [role='separator']",
      })
    ) {
      return;
    }

    const currentGroup = this.vault.groups.find((item) => item.id === group.id);
    if (!currentGroup) return;

    this.selectGroup(currentGroup.id);
    const preview = this.vault.beginGroupPreview(currentGroup.id);
    this.gesture = {
      kind: "dragGroup",
      groupId: currentGroup.id,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origPosX: currentGroup.posX,
      origPosY: currentGroup.posY,
      origParentGroupId: currentGroup.parentGroupId,
      moved: false,
      preview,
    };
  }

  wrapWidthPointerDown(event: CanvasPointerInput, group: Group): void {
    if (!this.prepareItemPointerDown(event)) return;

    const currentGroup = this.vault.groups.find((item) => item.id === group.id);
    if (!currentGroup) return;

    let origWidth: number;
    if (currentGroup.wrapWidth !== null) {
      origWidth = clampGroupWrapWidth(currentGroup.wrapWidth);
    } else {
      const measuredScreenWidth = this.geometry.measureGroupWidth(currentGroup.id);
      const worldWidth =
        measuredScreenWidth !== null && measuredScreenWidth > 0
          ? measuredScreenWidth / this.zoom
          : DEFAULT_GROUP_WRAP_WIDTH;
      origWidth = clampGroupWrapWidth(Math.round(worldWidth));
    }

    this.selectGroup(currentGroup.id);
    const preview = this.vault.beginGroupPreview(currentGroup.id);
    this.gesture = {
      kind: "resizeGroupWrapWidth",
      groupId: currentGroup.id,
      startClientX: event.clientX,
      origWidth,
      moved: false,
      preview,
    };
  }

  resizeCardPointerDown(event: CanvasPointerInput, card: Card): void {
    if (!this.prepareItemPointerDown(event)) return;

    const currentCard = this.vault.cards.find((item) => item.id === card.id);
    if (!currentCard) return;

    this.selectCard(currentCard.id);
    const preview = this.vault.beginCardPreview(currentCard.id);
    this.gesture = {
      kind: "resizeCard",
      cardId: currentCard.id,
      startClientX: event.clientX,
      startClientY: event.clientY,
      origWidth: currentCard.width,
      origImageHeight: currentCard.imageHeight,
      moved: false,
      preview,
    };
  }

  handlePointerMove(event: CanvasPointerInput): void {
    const gesture = this.gesture;
    switch (gesture.kind) {
      case "idle":
      case "committing":
        return;

      case "pan": {
        const dx = event.clientX - gesture.startClientX;
        const dy = event.clientY - gesture.startClientY;
        if (!gesture.moved && Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
        gesture.moved = true;
        this.setPan(gesture.origPanX + dx, gesture.origPanY + dy);
        return;
      }

      case "dragCard": {
        const dx = (event.clientX - gesture.startClientX) / this.zoom;
        const dy = (event.clientY - gesture.startClientY) / this.zoom;
        if (!gesture.moved && Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
        gesture.moved = true;

        this.setDropFeedback(
          this.geometry.findDropTargetGroup(event.clientX, event.clientY),
          null
        );

        if (gesture.origGroupId === null) {
          const nextX = Math.round((gesture.origPosX + dx) * 100) / 100;
          const nextY = Math.round((gesture.origPosY + dy) * 100) / 100;
          gesture.preview.preview({ posX: nextX, posY: nextY });
        }
        return;
      }

      case "dragGroup": {
        const dx = (event.clientX - gesture.startClientX) / this.zoom;
        const dy = (event.clientY - gesture.startClientY) / this.zoom;
        if (!gesture.moved && Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
        gesture.moved = true;

        const targetGid = this.geometry.findDropTargetGroup(
          event.clientX,
          event.clientY,
          {
            excludeGroupId: gesture.groupId,
            excludeDescendants: gesture.origParentGroupId === null,
          }
        );
        if (
          targetGid &&
          (targetGid === gesture.groupId ||
            isGroupDescendant(this.vault.groups, gesture.groupId, targetGid))
        ) {
          this.setDropFeedback(null, targetGid);
        } else {
          this.setDropFeedback(targetGid, null);
        }

        if (gesture.origParentGroupId === null) {
          const nextX = Math.round((gesture.origPosX + dx) * 100) / 100;
          const nextY = Math.round((gesture.origPosY + dy) * 100) / 100;
          gesture.preview.preview({ posX: nextX, posY: nextY });
        }
        return;
      }

      case "resizeCard": {
        const dx = (event.clientX - gesture.startClientX) / this.zoom;
        const dy = (event.clientY - gesture.startClientY) / this.zoom;
        if (!gesture.moved && Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
        gesture.moved = true;
        const nextWidth = clampCardWidth(Math.round(gesture.origWidth + dx));
        const nextImageHeight = clampCardImageHeight(
          Math.round(gesture.origImageHeight + dy)
        );
        gesture.preview.preview({ width: nextWidth, imageHeight: nextImageHeight });
        return;
      }

      case "resizeGroupWrapWidth": {
        const dx = (event.clientX - gesture.startClientX) / this.zoom;
        if (!gesture.moved && Math.abs(dx) < 1) return;
        gesture.moved = true;
        const nextWidth = clampGroupWrapWidth(Math.round(gesture.origWidth + dx));
        gesture.preview.preview({ wrapWidth: nextWidth });
        return;
      }
    }
  }

  async handlePointerUp(event: CanvasPointerInput = { clientX: 0, clientY: 0 }): Promise<void> {
    const gesture = this.gesture;
    switch (gesture.kind) {
      case "idle":
      case "committing":
        return;

      case "pan": {
        this.gesture = { kind: "idle" };
        if (gesture.moved) {
          this.suppressNextImageClick = true;
          await this.persistCameraNow();
        }
        return;
      }

      case "dragCard": {
        const hoveredTargetGroupId = this.dropTargetGroupId;
        this.setDropFeedback(null, null);

        if (!gesture.moved) {
          gesture.preview.cancel();
          this.gesture = { kind: "idle" };
          return;
        }

        if (gesture.hasImage) {
          this.suppressNextImageClick = true;
        }

        await this.commitDragDrop({
          preview: gesture.preview,
          itemId: gesture.cardId,
          origParentId: gesture.origGroupId,
          hoveredTargetGroupId,
          parentKey: "targetGroupId",
          event,
        });
        return;
      }

      case "dragGroup": {
        const hoveredTargetGroupId = this.dropTargetGroupId;
        const hoveredRejectedGroupId = this.dropRejectedGroupId;
        this.setDropFeedback(null, null);

        if (!gesture.moved) {
          gesture.preview.cancel();
          this.gesture = { kind: "idle" };
          return;
        }

        if (hoveredRejectedGroupId) {
          this.vault.reportError("Cannot move a group into itself or its descendants");
          gesture.preview.cancel();
          this.gesture = { kind: "idle" };
          return;
        }

        await this.commitDragDrop({
          preview: gesture.preview,
          itemId: gesture.groupId,
          origParentId: gesture.origParentGroupId,
          hoveredTargetGroupId,
          parentKey: "targetParentGroupId",
          event,
        });
        return;
      }

      case "resizeCard": {
        if (!gesture.moved) {
          gesture.preview.cancel();
          this.gesture = { kind: "idle" };
          return;
        }
        await this.commitGesture(gesture.preview, { kind: "resize" });
        return;
      }

      case "resizeGroupWrapWidth": {
        if (!gesture.moved) {
          gesture.preview.cancel();
          this.gesture = { kind: "idle" };
          return;
        }
        await this.commitGesture(gesture.preview, { kind: "wrapWidth" });
        return;
      }
    }
  }

  private cancelActiveGesture(options: {
    abortCommitting?: boolean;
    resetSpacePan?: boolean;
  } = {}): boolean {
    const { abortCommitting = false, resetSpacePan = false } = options;
    if (resetSpacePan) {
      this.spacePanActive = false;
    }

    const gesture = this.gesture;
    if (gesture.kind === "idle") {
      return false;
    }
    if (gesture.kind === "committing") {
      if (!abortCommitting) {
        return false;
      }
      this.gestureToken += 1;
      this.gesture = { kind: "idle" };
      this.setDropFeedback(null, null);
      return true;
    }

    switch (gesture.kind) {
      case "pan":
        this.panX = gesture.origPanX;
        this.panY = gesture.origPanY;
        break;
      case "dragCard":
      case "dragGroup":
      case "resizeCard":
      case "resizeGroupWrapWidth":
        gesture.preview.cancel();
        break;
    }

    this.gesture = { kind: "idle" };
    this.setDropFeedback(null, null);
    return true;
  }

  private async commitDragDrop<T extends Card | Group>(params: {
    preview: PreviewSession<T>;
    itemId: string;
    origParentId: string | null;
    hoveredTargetGroupId: string | null;
    parentKey: "targetGroupId" | "targetParentGroupId";
    event: CanvasPointerInput;
  }): Promise<void> {
    const { preview, itemId, origParentId, hoveredTargetGroupId, parentKey, event } = params;
    if (hoveredTargetGroupId) {
      const targetIndex = this.geometry.computeDropTargetIndex(
        hoveredTargetGroupId,
        event.clientX,
        event.clientY,
        itemId
      );
      await this.commitGesture(preview, {
        kind: "move",
        [parentKey]: hoveredTargetGroupId,
        targetIndex,
      });
    } else if (origParentId !== null) {
      const world = this.clientToWorld(event.clientX, event.clientY);
      await this.commitGesture(preview, {
        kind: "move",
        [parentKey]: null,
        posX: world.x,
        posY: world.y,
      });
    } else {
      await this.commitGesture(preview, { kind: "position" });
    }
  }

  private async commitGesture<T extends Card | Group>(
    preview: PreviewSession<T>,
    target: Parameters<PreviewSession<T>["commit"]>[0]
  ): Promise<void> {
    const token = ++this.gestureToken;
    this.gesture = { kind: "committing", token };
    try {
      await preview.commit(target);
    } catch (err) {
      if (!this.disposed && this.gesture.kind === "committing" && this.gesture.token === token) {
        this.vault.reportError(err);
      }
    } finally {
      if (this.gesture.kind === "committing" && this.gesture.token === token) {
        this.gesture = { kind: "idle" };
      }
    }
  }

  handlePointerCancel(): void {
    this.cancelActiveGesture({ resetSpacePan: true });
  }

  handleWindowBlur(): void {
    this.cancelActiveGesture({ resetSpacePan: true });
  }

  handleKeyDown(event: CanvasKeyInput): boolean {
    if (event.key === "Escape") {
      if (this.cancelActiveGesture()) {
        event.preventDefault?.();
        return true;
      }
      if (this.gesture.kind !== "idle") {
        return false;
      }
      if (this.lightboxCardId !== null) {
        event.preventDefault?.();
        this.closeLightbox();
        return true;
      }
      if (this.pendingDeleteCard !== null) {
        event.preventDefault?.();
        this.cancelPendingDelete();
        return true;
      }
      if (this.categoryPopoverCardId !== null) {
        event.preventDefault?.();
        this.closeCategoryPopover();
        return true;
      }
      if (this.schedulePopoverCardId !== null) {
        event.preventDefault?.();
        this.closeSchedulePopover();
        return true;
      }
      if (this.editingCardId !== null || this.editingGroupId !== null) {
        event.preventDefault?.();
        this.closeCardEditor();
        this.closeGroupEditor();
        return true;
      }
      const escapeActiveEl = typeof document !== "undefined" ? document.activeElement : null;
      if (isEditableTarget(escapeActiveEl) || isEditableTarget(event.target ?? null)) {
        return false;
      }
      if (this.hasSelection) {
        event.preventDefault?.();
        this.selectedCardId = null;
        this.selectedGroupId = null;
        return true;
      }
      return false;
    }

    const activeEl = typeof document !== "undefined" ? document.activeElement : null;
    if (isEditableTarget(activeEl) || isEditableTarget(event.target ?? null)) {
      return false;
    }
    if (isSpaceKey(event) && !event.metaKey && !event.ctrlKey) {
      event.preventDefault?.();
      this.spacePanActive = true;
      return true;
    }
    if (
      (event.key === "Delete" || event.key === "Backspace") &&
      this.gesture.kind === "idle" &&
      this.hasSelection
    ) {
      event.preventDefault?.();
      void this.deleteSelected();
      return true;
    }
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "v") {
      event.preventDefault?.();
      void this.pasteFromClipboard();
      return true;
    }
    return false;
  }

  handleKeyUp(event: CanvasKeyInput): void {
    if (isSpaceKey(event)) {
      this.spacePanActive = false;
    }
  }

  zoomIn(): void {
    if (!this.isCameraReadyForActiveTrip()) return;
    this.zoom = clampZoom(this.zoom * 1.25);
    void this.persistCameraNow();
  }

  zoomOut(): void {
    if (!this.isCameraReadyForActiveTrip()) return;
    this.zoom = clampZoom(this.zoom / 1.25);
    void this.persistCameraNow();
  }

  fitAll(shouldPersist = true): void {
    if (!this.isCameraReadyForActiveTrip()) return;
    const looseCards = this.vault.rootCards;
    const topGroups = this.vault.rootGroups;

    if (looseCards.length === 0 && topGroups.length === 0) {
      this.panX = 0;
      this.panY = 0;
      this.zoom = 1;
      if (shouldPersist) {
        void this.persistCameraNow();
      }
      return;
    }

    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;

    for (const card of looseCards) {
      minX = Math.min(minX, card.posX);
      minY = Math.min(minY, card.posY);
      maxX = Math.max(maxX, card.posX + card.width);
      maxY = Math.max(maxY, card.posY + (card.imagePath ? card.imageHeight + 80 : 140));
    }
    for (const group of topGroups) {
      minX = Math.min(minX, group.posX);
      minY = Math.min(minY, group.posY);
      maxX = Math.max(maxX, group.posX + (group.wrapWidth ?? 420));
      maxY = Math.max(maxY, group.posY + 240);
    }

    const { width: surfaceWidth, height: surfaceHeight } = this.geometry.measureSurface();
    const padding = 64;
    const contentW = Math.max(1, maxX - minX);
    const contentH = Math.max(1, maxY - minY);
    const fitZoom = clampZoom(
      Math.min(
        (surfaceWidth - padding * 2) / contentW,
        (surfaceHeight - padding * 2) / contentH,
        1.2
      )
    );

    const centerX = (minX + maxX) / 2;
    const centerY = (minY + maxY) / 2;
    this.zoom = fitZoom;
    this.panX = Math.round(surfaceWidth / 2 - centerX * fitZoom);
    this.panY = Math.round(surfaceHeight / 2 - centerY * fitZoom);

    if (shouldPersist) {
      void this.persistCameraNow();
    }
  }

  focusCard(cardId: string): boolean {
    if (!this.isCameraReadyForActiveTrip()) return false;
    const card = this.vault.cards.find((candidate) => candidate.id === cardId);
    if (!card) return false;

    this.selectCard(card.id);

    let worldX: number;
    let worldY: number;
    const measured = this.geometry.measureCardCenter?.(card.id) ?? null;
    if (measured) {
      const world = this.clientToWorld(measured.clientX, measured.clientY);
      worldX = world.x;
      worldY = world.y;
    } else if (card.groupId === null) {
      worldX = card.posX + card.width / 2;
      worldY = card.posY + (card.imagePath ? card.imageHeight + 80 : 140) / 2;
    } else {
      let rootGroup = this.vault.groups.find((g) => g.id === card.groupId) ?? null;
      const visited = new Set<string>();
      while (rootGroup?.parentGroupId && !visited.has(rootGroup.id)) {
        visited.add(rootGroup.id);
        const parent = this.vault.groups.find((g) => g.id === rootGroup!.parentGroupId);
        if (!parent) break;
        rootGroup = parent;
      }
      if (rootGroup) {
        worldX = rootGroup.posX + (rootGroup.wrapWidth ?? 420) / 2;
        worldY = rootGroup.posY + 120;
      } else {
        worldX = card.posX + card.width / 2;
        worldY = card.posY + 70;
      }
    }

    const { width: surfaceWidth, height: surfaceHeight } = this.geometry.measureSurface();
    this.panX = Math.round(surfaceWidth / 2 - worldX * this.zoom);
    this.panY = Math.round(surfaceHeight / 2 - worldY * this.zoom);

    const tripId = this.vault.activeTripId;
    if (tripId) {
      this.vault.setCachedCanvasCamera(tripId, {
        panX: this.panX,
        panY: this.panY,
        zoom: this.zoom,
      });
    }
    void this.persistCameraNow();
    return true;
  }

  persistCameraNow(): Promise<void> {
    const tripId = this.vault.activeTripId;
    this.flushPendingCameraSaveForOtherTrip(tripId);
    if (!tripId || !this.isCameraReadyForActiveTrip()) return Promise.resolve();

    this.clearCameraSaveTimer();
    this.pendingCameraSnapshot = null;

    return this.sendCameraSnapshot({
      tripId,
      cameraX: this.panX,
      cameraY: this.panY,
      cameraZoom: this.zoom,
    });
  }

  flushPendingCameraSave(): void {
    this.clearCameraSaveTimer();
    const snapshot = this.pendingCameraSnapshot;
    this.pendingCameraSnapshot = null;
    if (snapshot) {
      void this.sendCameraSnapshot(snapshot);
    }
  }

  selectCard(cardId: string | null): void {
    this.selectedCardId = cardId;
    if (cardId !== null) {
      this.selectedGroupId = null;
    }
  }

  selectGroup(groupId: string | null): void {
    this.selectedGroupId = groupId;
    if (groupId !== null) {
      this.selectedCardId = null;
    }
  }

  clearSelectionAndEditors(): void {
    this.selectedCardId = null;
    this.selectedGroupId = null;
    this.editingCardId = null;
    this.editingGroupId = null;
    this.categoryPopoverCardId = null;
    this.syncInlineEditingState();
  }

  editCard(card: Card): void {
    this.selectedCardId = card.id;
    this.selectedGroupId = null;
    this.editingGroupId = null;
    this.schedulePopoverCardId = null;
    this.categoryPopoverCardId = null;
    this.editingCardId = card.id;
    this.syncInlineEditingState();
  }

  closeCardEditor(): void {
    this.editingCardId = null;
    this.syncInlineEditingState();
  }

  editGroup(group: Group): void {
    this.selectedGroupId = group.id;
    this.selectedCardId = null;
    this.editingCardId = null;
    this.schedulePopoverCardId = null;
    this.categoryPopoverCardId = null;
    this.editingGroupId = group.id;
    this.syncInlineEditingState();
  }

  closeGroupEditor(): void {
    this.editingGroupId = null;
    this.syncInlineEditingState();
  }

  openSchedulePopover(cardId: string): void {
    this.editingCardId = null;
    this.editingGroupId = null;
    this.categoryPopoverCardId = null;
    this.schedulePopoverCardId = cardId;
    this.syncInlineEditingState();
  }

  closeSchedulePopover(): void {
    this.schedulePopoverCardId = null;
    this.syncInlineEditingState();
  }

  openCategoryPopover(cardId: string): void {
    this.editingCardId = null;
    this.editingGroupId = null;
    this.schedulePopoverCardId = null;
    this.categoryPopoverCardId = cardId;
    this.syncInlineEditingState();
  }

  closeCategoryPopover(): void {
    this.categoryPopoverCardId = null;
    this.syncInlineEditingState();
  }

  setDropFeedback(targetGroupId: string | null, rejectedGroupId: string | null): void {
    this.dropTargetGroupId = targetGroupId;
    this.dropRejectedGroupId = rejectedGroupId;
  }

  openLightbox(cardId: string): void {
    if (this.suppressNextImageClick) {
      this.suppressNextImageClick = false;
      return;
    }
    this.lightboxCardId = cardId;
  }

  closeLightbox(): void {
    this.lightboxCardId = null;
  }

  cancelPendingDelete(): void {
    this.pendingDeleteCard = null;
  }

  async confirmDeleteCard(cardId: string, mode?: DeleteCardMode): Promise<void> {
    try {
      await this.vault.deleteCard(cardId, mode);
      if (this.selectedCardId === cardId) this.selectedCardId = null;
      if (this.editingCardId === cardId) this.editingCardId = null;
      this.pendingDeleteCard = null;
      this.syncInlineEditingState();
    } catch (err) {
      this.vault.reportError(err);
    }
  }

  async deleteSelected(): Promise<void> {
    if (this.selectedCardId) {
      const card = this.vault.cards.find((item) => item.id === this.selectedCardId);
      if (!card) return;
      if (this.vault.cardScheduleMap.has(card.id)) {
        this.pendingDeleteCard = card;
        return;
      }
      await this.confirmDeleteCard(card.id);
      return;
    }

    if (this.selectedGroupId) {
      const idToDelete = this.selectedGroupId;
      try {
        await this.vault.deleteGroup(idToDelete);
        this.selectedGroupId = null;
        if (this.editingGroupId === idToDelete) {
          this.editingGroupId = null;
          this.syncInlineEditingState();
        }
      } catch (err) {
        this.vault.reportError(err);
      }
    }
  }

  async addBlankCard(): Promise<void> {
    const tripId = this.vault.activeTripId;
    if (!tripId) return;
    const center = this.getCenterWorld();
    const offset = (this.vault.cards.length % 5) * 20;
    try {
      const created = await this.vault.createCard({
        tripId,
        title: null,
        notes: null,
        sourceUrl: null,
        posX: center.x + offset,
        posY: center.y + offset,
      });
      this.selectCard(created.id);
    } catch (err) {
      this.vault.reportError(err);
    }
  }

  async addGroup(): Promise<void> {
    const tripId = this.vault.activeTripId;
    if (!tripId) return;
    const center = this.getCenterWorld();
    const offset = (this.vault.groups.length % 5) * 24;
    const color = GROUP_COLORS[this.vault.groups.length % GROUP_COLORS.length].key;
    try {
      const created = await this.vault.createGroup({
        tripId,
        parentGroupId: null,
        title: "New Group",
        color,
        posX: center.x + offset,
        posY: center.y + offset,
        wrapWidth: null,
      });
      this.selectGroup(created.id);
    } catch (err) {
      this.vault.reportError(err);
    }
  }

  async pasteFromClipboard(): Promise<void> {
    try {
      const center = this.getCenterWorld();
      const offset = (this.vault.cards.length % 5) * 20;
      const created = await this.vault.pasteFromClipboard(this.selectedCardId, {
        x: center.x + offset,
        y: center.y + offset,
      });
      if (!created) return;
      this.selectCard(created.id);
    } catch (err) {
      this.vault.reportError(err);
    }
  }

  private async runImageImport(importCards: () => Promise<Card[]>): Promise<void> {
    try {
      const createdCards = await importCards();
      if (createdCards.length > 0) {
        this.selectCard(createdCards[createdCards.length - 1].id);
      }
    } catch (err) {
      this.vault.reportError(err);
    }
  }

  async importImages(): Promise<void> {
    const center = this.getCenterWorld();
    await this.runImageImport(() => this.vault.pickAndImportImages(center));
  }

  async importNativeDroppedFiles(
    paths: string[],
    clientPosition: { x: number; y: number }
  ): Promise<void> {
    const world = this.clientToWorld(clientPosition.x, clientPosition.y);
    await this.runImageImport(() => this.vault.importImageFiles(paths, world));
  }

  async handleCanvasDrop(event: CanvasDropInput): Promise<void> {
    event.preventDefault?.();
    const files = Array.from(event.dataTransfer?.files ?? []);
    if (files.length === 0) return;
    const baseWorld = this.clientToWorld(event.clientX, event.clientY);
    await this.runImageImport(() => this.vault.importDroppedImages(files, baseWorld));
  }

  openUrl(url: string): void {
    void this.vault.openExternalUrl(url).catch((err) => this.vault.reportError(err));
  }

  pickImage(cardId: string): void {
    void this.vault.pickAndAttachImage(cardId).catch((err) => this.vault.reportError(err));
  }

  toggleImageFit(card: Card): void {
    const nextFit = card.imageFit === "fill" ? "fit" : "fill";
    void this.vault
      .updateCardImageFit({ id: card.id, imageFit: nextFit })
      .catch((err) => this.vault.reportError(err));
  }

  badgeClick(dayId: string, entryId: string | null): void {
    this.vault.jumpToScheduleEntry(dayId, entryId);
  }

  private clearCameraSaveTimer(): void {
    if (this.cameraSaveTimer !== null) {
      clearTimeout(this.cameraSaveTimer);
      this.cameraSaveTimer = null;
    }
  }

  private scheduleCameraPersist(): void {
    if (this.disposed) return;
    const tripId = this.vault.activeTripId;
    this.flushPendingCameraSaveForOtherTrip(tripId);
    if (!tripId || !this.isCameraReadyForActiveTrip()) return;

    const snapshot: UpdateTripCameraInput = {
      tripId,
      cameraX: this.panX,
      cameraY: this.panY,
      cameraZoom: this.zoom,
    };
    this.pendingCameraSnapshot = snapshot;

    this.clearCameraSaveTimer();
    this.cameraSaveTimer = setTimeout(() => {
      this.cameraSaveTimer = null;
      const toSave = this.pendingCameraSnapshot;
      this.pendingCameraSnapshot = null;
      if (toSave) {
        void this.sendCameraSnapshot(toSave);
      }
    }, CAMERA_PERSIST_DEBOUNCE_MS);
  }

  private async sendCameraSnapshot(snapshot: UpdateTripCameraInput): Promise<void> {
    try {
      await this.vault.updateTripCamera(snapshot);
    } catch (err) {
      this.vault.reportError(err);
    }
  }

  dispose(): void {
    if (this.isCameraReadyForActiveTrip() && this.vault.activeTripId) {
      this.vault.setCachedCanvasCamera(this.vault.activeTripId, {
        panX: this.panX,
        panY: this.panY,
        zoom: this.zoom,
      });
    }
    this.disposed = true;
    this.flushPendingCameraSave();
    this.cancelActiveGesture({ abortCommitting: true, resetSpacePan: true });
    this.cleanupEffects?.();
    this.cleanupEffects = null;
    this.vault.setInlineEditing("canvas", false);
  }
}
