// Stand-in for the desktop side, so the interface can be developed and shown in a normal browser. No real files.
import type { Api, FileInfo, Move, Run, Settings } from "./api";

const ROOT = "C:\\Users\\you\\Downloads";
const list: [string, string, string, number, number][] = [
  ["Tax_Invoice_Amazon_March.pdf", "Invoices", "Name contains \"Tax Invoice\"", 248e3, 20], ["INV-2026-014.pdf", "Invoices", "Name contains \"INV 2026\"", 91e3, 42], ["electricity bill feb.pdf", "Invoices", "Name contains \"bill\"", 130e3, 70],
  ["IMG_20260114_181203.jpg", "Images", ".jpg file", 4.1e6, 200], ["beach-sunset.png", "Images", ".png file", 2.7e6, 420], ["logo final FINAL.svg", "Images", ".svg file", 18e3, 12],
  ["Screenshot 2026-03-02 at 10.41.22.png", "Screenshots", "Name contains \"Screenshot\"", 860e3, 18], ["Screenshot 2026-03-02 at 10.41.22 (1).png", "Screenshots", "Name contains \"Screenshot\"", 860e3, 18],
  ["Operating Systems lecture 07.pdf", "Study materials", "Name contains \"lecture 07\"", 3.4e6, 95], ["DBMS notes unit 3.pdf", "Study materials", "Name contains \"notes\"", 1.9e6, 100], ["ML assignment 2.docx", "Study materials", "Name contains \"assignment 2\"", 340e3, 61],
  ["Resume_2026.docx", "Resumes", "Name contains \"Resume\"", 88e3, 9], ["AWS Certificate.pdf", "Certificates", "Name contains \"Certificate\"", 512e3, 300],
  ["trip-goa.mp4", "Videos", ".mp4 file", 812e6, 500], ["node-v24-x64.msi", "Installers", ".msi file", 31e6, 380], ["VSCodeSetup.exe", "Installers", ".exe file", 98e6, 410], ["dataset.zip", "Archives", ".zip file", 156e6, 33], ["budget.xlsx", "Spreadsheets", ".xlsx file", 44e3, 27],
];
const files: FileInfo[] = list.map(([name, , , size, days]) => ({ name, path: `${ROOT}\\${name}`, size, modified: new Date(Date.now() - days * 864e5).toISOString() }));
let settings: Settings = { rules: [], includeSubfolders: false, groupByYear: false, skipCategories: ["Other"], minAgeMinutes: 60 };
let runs: Run[] = [];
const done = new Map<string, string[]>();
const moved = () => new Set([...done.values()].flat());
const wait = <T>(v: T) => new Promise<T>((r) => setTimeout(() => r(structuredClone(v)), 250));

export const demo: Api = {
  preview: (root, s) => {
    const gone = moved();
    const moves: Move[] = list.filter((l) => !gone.has(`${ROOT}\\${l[0]}`) && !s.skipCategories.includes(l[1])).map(([name, cat, reason, size, days]) => {
      const folder = s.groupByYear ? `${cat}/${new Date(Date.now() - days * 864e5).getFullYear()}` : cat;
      return { from: `${ROOT}\\${name}`, to: `${root}\\${folder.replace("/", "\\")}\\${name}`, folder, reason, size };
    }).sort((a, b) => a.folder.localeCompare(b.folder));
    return wait({ root, moves, unchanged: 2 });
  },
  apply: (root, moves) => { const id = String(Date.now()); done.set(id, moves.map((m) => m.from)); runs = [{ id, root, at: new Date().toISOString(), files: moves.length, bytes: moves.reduce((n, m) => n + m.size, 0), undone: false }, ...runs]; return wait({ runId: id, moved: moves.length, failed: [] }); },
  undo: (id) => { const n = done.get(id)?.length ?? 0; done.delete(id); runs = runs.map((r) => (r.id === id ? { ...r, undone: true } : r)); return wait({ runId: id, moved: n, failed: [] }); },
  history: () => wait(runs),
  duplicates: () => wait([{ hash: "a", size: 860e3, files: [files[6], files[7]] }]),
  trash: (_r, _g, remove) => wait(remove.length),
  storage: (root) => {
    const kinds: Record<string, { kind: string; files: number; bytes: number }> = {};
    const kind = (n: string) => ({ pdf: "Documents", docx: "Documents", jpg: "Images", png: "Images", svg: "Images", mp4: "Videos", msi: "Installers", exe: "Installers", zip: "Archives", xlsx: "Spreadsheets" })[n.split(".").pop()!] ?? "Other";
    for (const f of files) { const k = (kinds[kind(f.name)] ??= { kind: kind(f.name), files: 0, bytes: 0 }); k.files++; k.bytes += f.size; }
    const stale = files.filter((f) => Date.now() - +new Date(f.modified) > 365 * 864e5);
    return wait({ root, files: files.length, bytes: files.reduce((n, f) => n + f.size, 0), byKind: Object.values(kinds).sort((a, b) => b.bytes - a.bytes), largest: [...files].sort((a, b) => b.size - a.size), stale, staleBytes: stale.reduce((n, f) => n + f.size, 0) });
  },
  loadSettings: () => wait(settings),
  saveSettings: (s) => { settings = structuredClone(s); return wait(undefined); },
  folders: () => wait(["Archives", "Audio", "Bank and tax", "Books", "Certificates", "Code", "Design", "Documents", "Fonts", "IDs", "Images", "Installers", "Invoices", "Other", "Presentations", "Resumes", "Screenshots", "Spreadsheets", "Study materials", "Tickets", "Videos"]),
  downloads: () => wait(ROOT),
  watch: () => wait(undefined),
  pickFolder: () => wait(ROOT),
  reveal: () => wait(undefined),
  onTidied: async () => () => {},
  onWatchStopped: async () => () => {},
};
