import { beforeEach, describe, expect, it } from "vitest";

import {
  clampDockWidth,
  DOCK_MIN_WIDTH,
  dockStore,
  handleDockShortcut,
  resetDockStoreForTests,
} from "@/stores/dock-store";

function press(key: string, init: KeyboardEventInit = { ctrlKey: true, shiftKey: true }) {
  const event = new KeyboardEvent("keydown", { key, cancelable: true, ...init });
  return { handled: handleDockShortcut(event), event };
}

describe("dock store", () => {
  beforeEach(() => {
    localStorage.clear();
    resetDockStoreForTests();
  });

  it("opens on a tab, switches tabs, and closes from the tab that is showing", () => {
    dockStore.toggle("changes");
    expect(dockStore.getState()).toMatchObject({ open: true, tab: "changes" });

    dockStore.toggle("artifacts");
    expect(dockStore.getState()).toMatchObject({ open: true, tab: "artifacts" });

    dockStore.toggle("artifacts");
    expect(dockStore.getState().open).toBe(false);
  });

  it("asks for focus only when the user opened it", () => {
    dockStore.show("browser");
    expect(dockStore.takeFocusRequest()).toBe(false);

    dockStore.toggle("changes");
    expect(dockStore.takeFocusRequest()).toBe(true);
    expect(dockStore.takeFocusRequest()).toBe(false);
  });

  it("maps Ctrl+Shift+F to Ficheiros; G, B, A (programador) estão escondidos", () => {
    // Changes/Browser/Artifacts escondidos da cara (modo-programador).
    for (const key of ["G", "B", "A"]) {
      expect(press(key).handled).toBe(false);
    }
    expect(dockStore.getState().open).toBe(false);

    expect(press("b", { ctrlKey: true }).handled).toBe(false);
    // Ctrl+Shift+F é Ficheiros (passo 4b); uma tecla sem atalho é ignorada.
    expect(press("F").handled).toBe(true);
    expect(dockStore.getState()).toMatchObject({ open: true, tab: "ficheiros" });
    press("F");
    expect(press("Z").handled).toBe(false);
    expect(dockStore.getState().open).toBe(false);
  });

  it("keeps room for the conversation when resized", () => {
    expect(clampDockWidth(100, 1200)).toBe(DOCK_MIN_WIDTH);
    expect(clampDockWidth(2000, 1200)).toBe(820);
    expect(clampDockWidth(Number.NaN, 1200)).toBe(504);
    expect(clampDockWidth(600, 500)).toBe(DOCK_MIN_WIDTH);
  });

  it("shares one width across tabs and restores it on the next launch", () => {
    dockStore.setWidth(640, 1600);
    dockStore.show("browser");
    dockStore.show("changes");
    expect(dockStore.getState().width).toBe(640);

    dockStore.persistWidth();
    resetDockStoreForTests();
    expect(dockStore.getState().width).toBe(clampDockWidth(640, window.innerWidth));
  });
});
