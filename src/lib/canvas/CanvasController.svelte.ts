import { untrack } from "svelte";
import type {
  Card,
  DeleteCardMode,
  Group,
  UpdateTripCameraInput,
} from "../domain/types";
import type { VaultState } from "../state/VaultState.svelte";
import { clampZoom } from "./bounds";
import type { CanvasGeometryAdapter } from "./geometry";

export interface CanvasWheelInput {
  deltaX: number;
  deltaY: number;
  ctrlKey: boolean;
  metaKey: boolean;
  clientX: number;
  clientY: number;
  preventDefault?: () => void;
}

const CAMERA_PERSIST_DEBOUNCE_MS = 80;

export class CanvasController {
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
  lightboxCardId = $state<string | null>(null);
  pendingDeleteCard = $state<Card | null>(null);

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
    });
  }

  get hasSelection(): boolean {
    return this.selectedCardId !== null || this.selectedGroupId !== null;
  }

  get lightboxCard(): Card | null {
    return this.vault.cards.find((card) => card.id === this.lightboxCardId) ?? null;
  }

  syncTripLifecycle(): void {
    const activeTripId = this.vault.activeTripId;
    const loadedTripId = this.vault.loadedTripId;
    const activeTrip = this.vault.activeTrip;

    untrack(() => {
      if (activeTripId !== this.observedTripId) {
        this.flushPendingCameraSave();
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
      if (activeTrip.cameraInitialized) {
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
    this.lightboxCardId = null;
    this.pendingDeleteCard = null;
    this.suppressNextImageClick = false;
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

  handleCanvasWheel(event: CanvasWheelInput): void {
    event.preventDefault?.();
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

  zoomIn(): void {
    this.zoom = clampZoom(this.zoom * 1.25);
    void this.persistCameraNow();
  }

  zoomOut(): void {
    this.zoom = clampZoom(this.zoom / 1.25);
    void this.persistCameraNow();
  }

  fitAll(shouldPersist = true): void {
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

  persistCameraNow(): Promise<void> {
    const tripId = this.vault.activeTripId;
    if (!tripId) return Promise.resolve();

    if (this.pendingCameraSnapshot && this.pendingCameraSnapshot.tripId !== tripId) {
      this.flushPendingCameraSave();
    } else {
      this.clearCameraSaveTimer();
      this.pendingCameraSnapshot = null;
    }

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
  }

  editCard(card: Card): void {
    this.selectedCardId = card.id;
    this.selectedGroupId = null;
    this.editingGroupId = null;
    this.schedulePopoverCardId = null;
    this.editingCardId = card.id;
  }

  closeCardEditor(): void {
    this.editingCardId = null;
  }

  editGroup(group: Group): void {
    this.selectedGroupId = group.id;
    this.selectedCardId = null;
    this.editingCardId = null;
    this.schedulePopoverCardId = null;
    this.editingGroupId = group.id;
  }

  closeGroupEditor(): void {
    this.editingGroupId = null;
  }

  openSchedulePopover(cardId: string): void {
    this.editingCardId = null;
    this.editingGroupId = null;
    this.schedulePopoverCardId = cardId;
  }

  closeSchedulePopover(): void {
    this.schedulePopoverCardId = null;
  }

  setDropFeedback(targetGroupId: string | null, rejectedGroupId: string | null): void {
    this.dropTargetGroupId = targetGroupId;
    this.dropRejectedGroupId = rejectedGroupId;
  }

  suppressNextImageLightbox(): void {
    this.suppressNextImageClick = true;
  }

  clearImageLightboxSuppression(): void {
    this.suppressNextImageClick = false;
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
        }
      } catch (err) {
        this.vault.reportError(err);
      }
    }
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

  startScheduleDrag(card: Card, clientX: number, clientY: number): void {
    this.vault.startScheduleDrag(card, clientX, clientY);
  }

  badgeClick(dayId: string, entryId: string | null): void {
    this.vault.showScheduleEntry(dayId, entryId);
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
    if (!tripId) return;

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
    this.disposed = true;
    this.flushPendingCameraSave();
    this.cleanupEffects?.();
    this.cleanupEffects = null;
  }
}
