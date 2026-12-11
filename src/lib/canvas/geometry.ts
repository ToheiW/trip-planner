export const DEFAULT_CANVAS_SURFACE_WIDTH = 900;
export const DEFAULT_CANVAS_SURFACE_HEIGHT = 600;

export interface CanvasSurfaceRect {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface FindDropTargetGroupOptions {
  excludeGroupId?: string;
  excludeDescendants?: boolean;
}

export interface CanvasGeometryAdapter {
  measureSurface(): CanvasSurfaceRect;
  measureGroupWidth(groupId: string): number | null;
  measureCardCenter?(cardId: string): { clientX: number; clientY: number } | null;
  findDropTargetGroup(
    clientX: number,
    clientY: number,
    options?: FindDropTargetGroupOptions
  ): string | null;
  computeDropTargetIndex(
    groupId: string,
    clientX: number,
    clientY: number,
    draggedItemId: string
  ): number | null;
}

function getDomDepth(el: Element): number {
  let depth = 0;
  let curr: Element | null = el;
  while (curr.parentElement) {
    depth++;
    curr = curr.parentElement;
  }
  return depth;
}

function isInsideGroupElement(el: HTMLElement, ancestorGroupId: string): boolean {
  let curr: HTMLElement | null = el.parentElement;
  while (curr) {
    if (curr.dataset.groupId === ancestorGroupId) return true;
    curr = curr.parentElement;
  }
  return false;
}

/**
 * Browser DOM implementation of `CanvasGeometryAdapter` scoped to the Canvas surface element
 * (falling back to `document` before mount).
 */
export function createDomCanvasGeometry(
  getSurfaceEl: () => HTMLElement | null
): CanvasGeometryAdapter {
  const getQueryRoot = (): ParentNode => getSurfaceEl() ?? document;

  return {
    measureSurface(): CanvasSurfaceRect {
      const rect = getSurfaceEl()?.getBoundingClientRect();
      return {
        left: rect ? rect.left : 0,
        top: rect ? rect.top : 0,
        width: rect && rect.width > 0 ? rect.width : DEFAULT_CANVAS_SURFACE_WIDTH,
        height: rect && rect.height > 0 ? rect.height : DEFAULT_CANVAS_SURFACE_HEIGHT,
      };
    },

    measureGroupWidth(groupId: string): number | null {
      const candidates = getQueryRoot().querySelectorAll<HTMLElement>("[data-group-id]");
      for (const el of candidates) {
        if (el.dataset.groupId !== groupId) continue;
        const width = el.getBoundingClientRect().width;
        return width > 0 ? width : null;
      }
      return null;
    },

    measureCardCenter(cardId: string): { clientX: number; clientY: number } | null {
      const candidates = getQueryRoot().querySelectorAll<HTMLElement>("[data-card-id]");
      for (const el of candidates) {
        if (el.dataset.cardId !== cardId) continue;
        const rect = el.getBoundingClientRect();
        if (rect.width <= 0 || rect.height <= 0) return null;
        return {
          clientX: rect.left + rect.width / 2,
          clientY: rect.top + rect.height / 2,
        };
      }
      return null;
    },

    findDropTargetGroup(
      clientX: number,
      clientY: number,
      options?: FindDropTargetGroupOptions
    ): string | null {
      const excludeGroupId = options?.excludeGroupId;
      const excludeDescendants = options?.excludeDescendants ?? false;
      const candidates = getQueryRoot().querySelectorAll<HTMLElement>("[data-group-id]");
      let bestId: string | null = null;
      let bestDepth = -1;

      for (const el of candidates) {
        const gid = el.dataset.groupId;
        if (!gid) continue;
        if (excludeGroupId) {
          if (gid === excludeGroupId) continue;
          if (excludeDescendants && isInsideGroupElement(el, excludeGroupId)) continue;
        }
        const rect = el.getBoundingClientRect();
        if (rect.width <= 0 || rect.height <= 0) continue;
        const inside =
          clientX >= rect.left &&
          clientX <= rect.right &&
          clientY >= rect.top &&
          clientY <= rect.bottom;
        if (!inside) continue;

        const depth = getDomDepth(el);
        if (depth > bestDepth) {
          bestDepth = depth;
          bestId = gid;
        }
      }

      return bestId;
    },

    computeDropTargetIndex(
      groupId: string,
      clientX: number,
      clientY: number,
      draggedItemId: string
    ): number | null {
      const childEls = Array.from(
        getQueryRoot().querySelectorAll<HTMLElement>("[data-group-child-of]")
      ).filter(
        (el) =>
          el.dataset.groupChildOf === groupId && el.dataset.childId !== draggedItemId
      );

      if (childEls.length === 0) return 0;

      let validRectCount = 0;
      for (let i = 0; i < childEls.length; i++) {
        const rect = childEls[i].getBoundingClientRect();
        if (rect.width <= 0 || rect.height <= 0) continue;
        validRectCount++;
        const midX = rect.left + rect.width / 2;
        const midY = rect.top + rect.height / 2;
        if (
          clientY < rect.top ||
          (clientY <= rect.bottom && clientX < midX) ||
          clientY < midY - rect.height * 0.25
        ) {
          return i;
        }
      }

      return validRectCount > 0 ? childEls.length : null;
    },
  };
}
