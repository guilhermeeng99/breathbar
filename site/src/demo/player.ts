import type { PanelSnapshot, RescanAck } from "@/lib/ipc";
import { quitting, type SceneName, sceneSnapshot, withoutApp } from "./scenes";

/**
 * Plays a scene as Rust would, much faster (SPEC-0028 §3.3): quitting an app and
 * checking the storage again both end. A new scene cancels whatever is running.
 */
export const QUIT_MS = 900;
export const SCAN_MS = 1500;

export type Player = {
  scene: () => SceneName;
  snapshot: () => PanelSnapshot;
  play: (scene: SceneName) => void;
  quit: (key: string) => "sent";
  rescan: () => RescanAck;
};

export function createPlayer(
  first: SceneName,
  show: (snapshot: PanelSnapshot, scene: SceneName) => void,
  now: () => number = () => Math.floor(Date.now() / 1000),
): Player {
  let scene = first;
  let seq = 1;
  let snapshot = sceneSnapshot(scene, seq, now());
  let timers: ReturnType<typeof setTimeout>[] = [];

  function set(next: PanelSnapshot) {
    snapshot = next;
    show(snapshot, scene);
  }

  // Every step starts from the snapshot of that moment, so two can overlap.
  function later(ms: number, step: () => PanelSnapshot) {
    timers.push(setTimeout(() => set(step()), ms));
  }

  function withScan(running: boolean, finishedAt?: number): PanelSnapshot {
    const { storage } = snapshot;
    if (!storage) return { ...snapshot, seq: ++seq };
    const scan = { ...storage.scan, running };
    if (finishedAt !== undefined && scan.result) {
      scan.lastAttemptUnix = finishedAt;
      scan.result = { ...scan.result, finishedAtUnix: finishedAt };
    }
    return { ...snapshot, seq: ++seq, storage: { ...storage, scan } };
  }

  return {
    scene: () => scene,
    snapshot: () => snapshot,
    play(next) {
      timers.forEach(clearTimeout);
      timers = [];
      scene = next;
      set(sceneSnapshot(scene, ++seq, now()));
    },
    quit(key) {
      later(0, () => quitting(snapshot, key, ++seq));
      later(QUIT_MS, () => withoutApp(snapshot, key, ++seq));
      return "sent";
    },
    rescan() {
      const startedAtUnix = now();
      if (snapshot.storage?.scan.running) return { startedAtUnix, outcome: "alreadyRunning" };
      later(0, () => withScan(true));
      later(SCAN_MS, () => withScan(false, now()));
      return { startedAtUnix, outcome: "started" };
    },
  };
}
