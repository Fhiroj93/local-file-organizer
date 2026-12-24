import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { demo } from "./demo";

export interface FileInfo { path: string; name: string; size: number; modified: string }
export interface Move { from: string; to: string; folder: string; reason: string; size: number }
export interface Plan { root: string; moves: Move[]; unchanged: number }
export interface Outcome { runId: string; moved: number; failed: { path: string; error: string }[] }
export interface Run { id: string; root: string; at: string; files: number; bytes: number; undone: boolean }
export interface DuplicateGroup { hash: string; size: number; files: FileInfo[] }
export interface Stats { root: string; files: number; bytes: number; byKind: { kind: string; files: number; bytes: number }[]; largest: FileInfo[]; stale: FileInfo[]; staleBytes: number }
export interface Rule { name: string; enabled: boolean; extensions: string[]; nameMatches: string; largerThanMb: number | null; olderThanDays: number | null; action: "move" | "leave"; destination: string; rename: string }
export interface Settings { rules: Rule[]; includeSubfolders: boolean; groupByYear: boolean; skipCategories: string[]; minAgeMinutes: number }

export interface Api {
  preview(folder: string, settings: Settings): Promise<Plan>;
  apply(root: string, moves: Move[]): Promise<Outcome>;
  undo(id: string): Promise<Outcome>;
  history(): Promise<Run[]>;
  duplicates(folder: string): Promise<DuplicateGroup[]>;
  trash(root: string, group: DuplicateGroup, remove: string[]): Promise<number>;
  storage(folder: string): Promise<Stats>;
  loadSettings(): Promise<Settings>;
  saveSettings(settings: Settings): Promise<void>;
  folders(): Promise<string[]>;
  downloads(): Promise<string | null>;
  watch(folder: string | null): Promise<void>;
  pickFolder(): Promise<string | null>;
  reveal(path: string): Promise<void>;
  onTidied(fn: (o: Outcome) => void): Promise<() => void>;
  onWatchStopped(fn: (why: string) => void): Promise<() => void>;
}

const desktop: Api = {
  preview: (folder, settings) => invoke("preview", { folder, settings }),
  apply: (root, moves) => invoke("apply_moves", { root, moves }),
  undo: (id) => invoke("undo", { id }),
  history: () => invoke("history"),
  duplicates: (folder) => invoke("find_duplicates", { folder }),
  trash: (root, group, remove) => invoke("trash_duplicates", { root, group, remove }),
  storage: (folder) => invoke("storage", { folder }),
  loadSettings: () => invoke("load_settings"),
  saveSettings: (settings) => invoke("save_settings", { settings }),
  folders: () => invoke("folders"),
  downloads: () => invoke("downloads"),
  watch: (folder) => invoke("set_watch", { folder }),
  pickFolder: () => open({ directory: true, title: "Choose a folder to organize" }),
  reveal: (path) => revealItemInDir(path),
  onTidied: (fn) => listen<Outcome>("tidied", (e) => fn(e.payload)),
  onWatchStopped: (fn) => listen<string>("watch-stopped", (e) => fn(e.payload)),
};

export const isDemo = !isTauri();
export const api: Api = isDemo ? demo : desktop;
